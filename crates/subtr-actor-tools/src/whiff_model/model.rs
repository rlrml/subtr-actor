//! Inference for gradient-boosted trees exported by `scripts/whiff_model`.
//!
//! The export mirrors scikit-learn's multiclass `GradientBoostingClassifier`:
//! raw scores start at the log class prior, each stage adds
//! `learning_rate * tree(x)` per class, and probabilities are the softmax.

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Tree {
    pub feature: Vec<i64>,
    pub threshold: Vec<f64>,
    pub left: Vec<i64>,
    pub right: Vec<i64>,
    pub value: Vec<f64>,
}

impl Tree {
    fn validate(&self, feature_count: usize) -> anyhow::Result<()> {
        let node_count = self.value.len();
        anyhow::ensure!(node_count > 0, "tree must have at least one node");
        anyhow::ensure!(
            self.feature.len() == node_count
                && self.threshold.len() == node_count
                && self.left.len() == node_count
                && self.right.len() == node_count,
            "tree arrays must all have equal length ({node_count})"
        );
        for node in 0..node_count {
            if self.left[node] >= 0 {
                let left = usize::try_from(self.left[node])
                    .ok()
                    .filter(|&i| i < node_count);
                let right = usize::try_from(self.right[node])
                    .ok()
                    .filter(|&i| i < node_count);
                let feature = usize::try_from(self.feature[node])
                    .ok()
                    .filter(|&i| i < feature_count);
                anyhow::ensure!(
                    left.is_some() && right.is_some(),
                    "tree node {node} has out-of-bounds child ({}, {})",
                    self.left[node],
                    self.right[node]
                );
                anyhow::ensure!(
                    feature.is_some(),
                    "tree node {node} has out-of-bounds feature index {}",
                    self.feature[node]
                );
            }
        }
        // Check for cycles reachable from root node 0 using 3-color DFS.
        let mut color = vec![0u8; node_count];
        let mut stack: Vec<(usize, bool)> = vec![(0, false)];
        while let Some((node, exiting)) = stack.pop() {
            if exiting {
                color[node] = 2;
                continue;
            }
            match color[node] {
                1 => anyhow::bail!("tree contains a cycle at node {node}"),
                2 => continue,
                _ => {}
            }
            color[node] = 1;
            stack.push((node, true));
            if self.left[node] >= 0 {
                let right = self.right[node] as usize;
                let left = self.left[node] as usize;
                if color[right] == 1 || color[left] == 1 {
                    anyhow::bail!("tree contains a cycle from node {node}");
                }
                stack.push((right, false));
                stack.push((left, false));
            }
        }
        Ok(())
    }

    fn predict(&self, x: &[f64]) -> f64 {
        let mut node = 0usize;
        let max_steps = self.value.len();
        let mut steps = 0usize;
        while node < self.left.len() && self.left[node] >= 0 {
            if steps >= max_steps {
                break;
            }
            steps += 1;
            let Some(&raw_feature) = self.feature.get(node) else {
                break;
            };
            let Ok(feature) = usize::try_from(raw_feature) else {
                break;
            };
            let Some(&val) = x.get(feature) else {
                break;
            };
            let Some(&threshold) = self.threshold.get(node) else {
                break;
            };
            let raw_next = if val <= threshold {
                self.left[node]
            } else {
                match self.right.get(node) {
                    Some(&next) => next,
                    None => break,
                }
            };
            let Ok(next) = usize::try_from(raw_next) else {
                break;
            };
            if next >= self.value.len() {
                break;
            }
            node = next;
        }
        self.value.get(node).copied().unwrap_or(0.0)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct WhiffModel {
    pub name: String,
    pub classes: Vec<String>,
    pub feature_names: Vec<String>,
    pub feature_version: String,
    pub missing_value: f64,
    pub learning_rate: f64,
    pub init_log_prior: Vec<f64>,
    pub stages: Vec<Vec<Tree>>,
    /// Minimum probability for event classes to win the argmax.
    #[serde(default)]
    pub thresholds: std::collections::BTreeMap<String, f64>,
}

impl WhiffModel {
    pub fn from_json(text: &str) -> anyhow::Result<Self> {
        let model: Self = serde_json::from_str(text)?;
        anyhow::ensure!(
            model.feature_names.len() == super::features::FEATURE_NAMES.len()
                && model
                    .feature_names
                    .iter()
                    .zip(super::features::FEATURE_NAMES)
                    .all(|(a, b)| a == b),
            "model feature order does not match this build"
        );
        anyhow::ensure!(
            model.feature_version == super::features::FEATURE_VERSION,
            "model feature version {} does not match {}",
            model.feature_version,
            super::features::FEATURE_VERSION
        );
        anyhow::ensure!(!model.classes.is_empty(), "model classes must not be empty");
        anyhow::ensure!(
            model.classes.len() == model.init_log_prior.len(),
            "model classes length ({}) does not match init_log_prior length ({})",
            model.classes.len(),
            model.init_log_prior.len()
        );
        for (stage_idx, stage) in model.stages.iter().enumerate() {
            anyhow::ensure!(
                stage.len() == model.classes.len(),
                "stage {stage_idx} length ({}) does not match classes length ({})",
                stage.len(),
                model.classes.len()
            );
            for (class_idx, tree) in stage.iter().enumerate() {
                tree.validate(model.feature_names.len()).map_err(|err| {
                    anyhow::anyhow!("invalid tree at stage {stage_idx} class {class_idx}: {err}")
                })?;
            }
        }
        Ok(model)
    }

    pub fn predict_proba(&self, features: &[f64]) -> Vec<f64> {
        let x: Vec<f64> = features
            .iter()
            .map(|v| if v.is_nan() { self.missing_value } else { *v })
            .collect();
        let mut raw = self.init_log_prior.clone();
        for stage in &self.stages {
            for (k, tree) in stage.iter().enumerate() {
                raw[k] += self.learning_rate * tree.predict(&x);
            }
        }
        let max = raw.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let exp: Vec<f64> = raw.iter().map(|r| (r - max).exp()).collect();
        let total: f64 = exp.iter().sum();
        exp.iter().map(|e| e / total).collect()
    }

    /// Thresholded argmax, matching `modeling.predict_classes`.
    pub fn predict_class(&self, features: &[f64]) -> &str {
        let proba = self.predict_proba(features);
        let mut order: Vec<usize> = (0..proba.len()).collect();
        order.sort_by(|a, b| proba[*b].total_cmp(&proba[*a]));
        let best = order[0];
        let name = self.classes[best].as_str();
        match self.thresholds.get(name) {
            Some(threshold) if proba[best] < *threshold => order
                .iter()
                .map(|k| self.classes[*k].as_str())
                .find(|class| !self.thresholds.contains_key(*class))
                .unwrap_or(name),
            _ => name,
        }
    }
}

#[cfg(test)]
#[path = "model_tests.rs"]
mod tests;
