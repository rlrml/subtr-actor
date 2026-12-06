use crate::boost_pad_locations::{
    PadPositionEstimate, STANDARD_PAD_MATCH_RADIUS_BIG, STANDARD_PAD_MATCH_RADIUS_SMALL,
    standard_soccar_boost_pad_layout,
};
use crate::util::hash::{HashMap, HashSet};
use crate::*;
use std::collections::BTreeMap;

#[derive(Debug, Clone)]
pub(crate) struct BoostPadResolutionState {
    layout: &'static [(glam::Vec3, BoostPadSize)],
    observed_pad_positions: HashMap<String, PadPositionEstimate>,
    known_pad_indices: BTreeMap<String, usize>,
}

impl Default for BoostPadResolutionState {
    fn default() -> Self {
        Self::for_layout(standard_soccar_boost_pad_layout())
    }
}

impl BoostPadResolutionState {
    pub(crate) fn for_layout(layout: &'static [(glam::Vec3, BoostPadSize)]) -> Self {
        Self {
            layout,
            observed_pad_positions: HashMap::default(),
            known_pad_indices: BTreeMap::new(),
        }
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::for_layout(self.layout);
    }

    pub(crate) fn observe_pickup(&mut self, pad_id: &str, observed_position: glam::Vec3) {
        self.observed_pad_positions
            .entry(pad_id.to_owned())
            .or_default()
            .observe(observed_position);

        if let Some((index, _)) = self.infer_pad_details_from_position(pad_id, observed_position) {
            self.known_pad_indices.insert(pad_id.to_owned(), index);
        }
    }

    pub(crate) fn resolved_boost_pads(&self) -> Vec<ResolvedBoostPad> {
        self.layout
            .iter()
            .enumerate()
            .map(|(index, (position, size))| ResolvedBoostPad {
                index,
                pad_id: self
                    .known_pad_indices
                    .iter()
                    .find_map(|(pad_id, pad_index)| (*pad_index == index).then(|| pad_id.clone())),
                size: *size,
                position: glam_to_vec(position),
            })
            .collect()
    }

    fn estimated_pad_position(&self, pad_id: &str) -> Option<glam::Vec3> {
        self.observed_pad_positions
            .get(pad_id)
            .and_then(PadPositionEstimate::mean)
    }

    fn observed_pad_positions(&self, pad_id: &str) -> &[glam::Vec3] {
        self.observed_pad_positions
            .get(pad_id)
            .map(PadPositionEstimate::observations)
            .unwrap_or(&[])
    }

    fn pad_match_radius(pad_size: BoostPadSize) -> f32 {
        match pad_size {
            BoostPadSize::Big => STANDARD_PAD_MATCH_RADIUS_BIG,
            BoostPadSize::Small => STANDARD_PAD_MATCH_RADIUS_SMALL,
        }
    }

    fn infer_pad_details_from_position(
        &self,
        pad_id: &str,
        observed_position: glam::Vec3,
    ) -> Option<(usize, BoostPadSize)> {
        let observed_position = self
            .estimated_pad_position(pad_id)
            .unwrap_or(observed_position);
        if !observed_position.is_finite() {
            return None;
        }
        let layout = self.layout;
        let used_indices: HashSet<usize> = self
            .known_pad_indices
            .iter()
            .filter(|(known_pad_id, _)| known_pad_id.as_str() != pad_id)
            .map(|(_, index)| *index)
            .collect();
        let observed_positions = self.observed_pad_positions(pad_id);
        let best_candidate = |allow_used: bool| {
            layout
                .iter()
                .enumerate()
                .filter(|(index, _)| allow_used || !used_indices.contains(index))
                .filter_map(|(index, (candidate_position, size))| {
                    let radius = Self::pad_match_radius(*size);
                    let mut vote_count = 0usize;
                    let mut total_vote_distance = 0.0f32;
                    let mut best_vote_distance = f32::INFINITY;

                    for position in observed_positions {
                        let distance = position.distance(*candidate_position);
                        if distance <= radius {
                            vote_count += 1;
                            total_vote_distance += distance;
                            best_vote_distance = best_vote_distance.min(distance);
                        }
                    }

                    if vote_count == 0 {
                        return None;
                    }

                    let representative_distance = observed_position.distance(*candidate_position);
                    if !representative_distance.is_finite() {
                        return None;
                    }
                    Some((
                        index,
                        *size,
                        vote_count,
                        total_vote_distance / vote_count as f32,
                        best_vote_distance,
                        representative_distance,
                    ))
                })
                .max_by(|left, right| {
                    left.2
                        .cmp(&right.2)
                        .then_with(|| right.3.total_cmp(&left.3))
                        .then_with(|| right.4.total_cmp(&left.4))
                        .then_with(|| right.5.total_cmp(&left.5))
                        .then_with(|| right.0.cmp(&left.0))
                })
                .map(|(index, size, _, _, _, _)| (index, size))
        };

        best_candidate(false).or_else(|| best_candidate(true))
    }
}

#[cfg(test)]
#[path = "boost_pad_resolution_tests.rs"]
mod tests;
