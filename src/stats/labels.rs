use crate::util::hash::HashSet;
use serde::{Deserialize, Deserializer, Serialize};
use std::sync::{Mutex, OnceLock};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, ts_rs::TS)]
#[ts(export)]
pub struct StatLabel {
    pub key: &'static str,
    pub value: &'static str,
}

impl StatLabel {
    pub const fn new(key: &'static str, value: &'static str) -> Self {
        Self { key, value }
    }
}

/// Stack-backed buffer for collecting and sorting small label sets (typically 1..=4
/// labels) without heap allocation on lookup/increment hits.
#[allow(clippy::large_enum_variant)]
enum SmallLabels {
    Inline { buf: [StatLabel; 8], len: usize },
    Heap(Vec<StatLabel>),
}

impl SmallLabels {
    fn from_sorted_iter<I>(iter: I) -> Self
    where
        I: IntoIterator<Item = StatLabel>,
    {
        let mut buf = [StatLabel::new("", ""); 8];
        let mut len = 0usize;
        let mut iter = iter.into_iter();
        while let Some(label) = iter.next() {
            if len < buf.len() {
                buf[len] = label;
                len += 1;
            } else {
                let mut vec = Vec::with_capacity(len + 1 + iter.size_hint().0);
                vec.extend_from_slice(&buf);
                vec.push(label);
                vec.extend(iter);
                vec.sort_by(cmp_stat_label);
                return Self::Heap(vec);
            }
        }
        let slice = &mut buf[..len];
        // Insertion sort for tiny slices (<= 8 elements) avoids slice::sort overhead.
        for i in 1..slice.len() {
            let mut j = i;
            while j > 0 && cmp_stat_label(&slice[j - 1], &slice[j]).is_gt() {
                slice.swap(j - 1, j);
                j -= 1;
            }
        }
        Self::Inline { buf, len }
    }

    fn as_slice(&self) -> &[StatLabel] {
        match self {
            Self::Inline { buf, len } => &buf[..*len],
            Self::Heap(vec) => vec.as_slice(),
        }
    }

    fn into_vec(self) -> Vec<StatLabel> {
        match self {
            Self::Inline { buf, len } => buf[..len].to_vec(),
            Self::Heap(vec) => vec,
        }
    }
}

#[inline]
fn cmp_stat_label(left: &StatLabel, right: &StatLabel) -> std::cmp::Ordering {
    let key_ord = if std::ptr::eq(left.key, right.key) {
        std::cmp::Ordering::Equal
    } else {
        left.key.cmp(right.key)
    };
    if key_ord != std::cmp::Ordering::Equal {
        return key_ord;
    }
    if std::ptr::eq(left.value, right.value) {
        std::cmp::Ordering::Equal
    } else {
        left.value.cmp(right.value)
    }
}

#[inline]
fn cmp_stat_labels(left: &[StatLabel], right: &[StatLabel]) -> std::cmp::Ordering {
    let len = left.len().min(right.len());
    for i in 0..len {
        let ord = cmp_stat_label(&left[i], &right[i]);
        if ord != std::cmp::Ordering::Equal {
            return ord;
        }
    }
    left.len().cmp(&right.len())
}

#[inline]
fn stat_labels_eq(left: &[StatLabel], right: &[StatLabel]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    left.iter().zip(right).all(|(a, b)| {
        (std::ptr::eq(a.key, b.key) || a.key == b.key)
            && (std::ptr::eq(a.value, b.value) || a.value == b.value)
    })
}

impl<'de> Deserialize<'de> for StatLabel {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        #[derive(Deserialize)]
        struct OwnedStatLabel {
            key: String,
            value: String,
        }

        let owned = OwnedStatLabel::deserialize(deserializer)?;
        Ok(Self {
            key: intern_string(owned.key),
            value: intern_string(owned.value),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct LabeledCountEntry {
    pub labels: Vec<StatLabel>,
    pub count: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct LabeledCounts {
    pub entries: Vec<LabeledCountEntry>,
}

impl LabeledCounts {
    pub fn increment<I>(&mut self, labels: I)
    where
        I: IntoIterator<Item = StatLabel>,
    {
        let labels = SmallLabels::from_sorted_iter(labels);
        let slice = labels.as_slice();

        match self
            .entries
            .binary_search_by(|entry| cmp_stat_labels(entry.labels.as_slice(), slice))
        {
            Ok(index) => {
                self.entries[index].count += 1;
            }
            Err(index) => {
                self.entries.insert(
                    index,
                    LabeledCountEntry {
                        labels: labels.into_vec(),
                        count: 1,
                    },
                );
            }
        }
    }

    /// Copies entries from `other` into `self`, reusing existing `Vec<StatLabel>`
    /// allocations when the label sets match.
    pub(crate) fn copy_from(&mut self, other: &Self) {
        let shared = self.entries.len().min(other.entries.len());
        for (dst, src) in self.entries[..shared]
            .iter_mut()
            .zip(&other.entries[..shared])
        {
            if !stat_labels_eq(&dst.labels, &src.labels) {
                dst.labels.clear();
                dst.labels.extend_from_slice(&src.labels);
            }
            dst.count = src.count;
        }
        if other.entries.len() > shared {
            self.entries.extend(other.entries[shared..].iter().cloned());
        } else {
            self.entries.truncate(other.entries.len());
        }
    }

    pub fn count_matching(&self, required_labels: &[StatLabel]) -> u32 {
        self.entries
            .iter()
            .filter(|entry| {
                required_labels
                    .iter()
                    .all(|required_label| entry.labels.contains(required_label))
            })
            .map(|entry| entry.count)
            .sum()
    }

    pub fn count_exact(&self, labels: &[StatLabel]) -> u32 {
        let normalized = SmallLabels::from_sorted_iter(labels.iter().copied());
        let slice = normalized.as_slice();

        self.entries
            .binary_search_by(|entry| cmp_stat_labels(entry.labels.as_slice(), slice))
            .map(|index| self.entries[index].count)
            .unwrap_or(0)
    }

    pub fn total(&self) -> u32 {
        self.entries.iter().map(|entry| entry.count).sum()
    }

    pub fn complete_from_label_sets(label_sets: &[&[StatLabel]], counts: &Self) -> Self {
        fn append_entries(
            label_sets: &[&[StatLabel]],
            index: usize,
            labels: &mut Vec<StatLabel>,
            counts: &LabeledCounts,
            entries: &mut Vec<LabeledCountEntry>,
        ) {
            if index == label_sets.len() {
                let mut normalized_labels = labels.clone();
                normalized_labels.sort();
                entries.push(LabeledCountEntry {
                    count: counts.count_matching(&normalized_labels),
                    labels: normalized_labels,
                });
                return;
            }

            for label in label_sets[index] {
                labels.push(*label);
                append_entries(label_sets, index + 1, labels, counts, entries);
                labels.pop();
            }
        }

        let mut entries = Vec::new();
        append_entries(label_sets, 0, &mut Vec::new(), counts, &mut entries);
        entries.sort_by(|left, right| left.labels.cmp(&right.labels));
        Self { entries }
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct LabeledFloatSumEntry {
    pub labels: Vec<StatLabel>,
    pub value: f32,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ts_rs::TS)]
#[ts(export)]
pub struct LabeledFloatSums {
    pub entries: Vec<LabeledFloatSumEntry>,
}

impl LabeledFloatSums {
    pub fn add<I>(&mut self, labels: I, value: f32)
    where
        I: IntoIterator<Item = StatLabel>,
    {
        let labels = SmallLabels::from_sorted_iter(labels);
        let slice = labels.as_slice();

        match self
            .entries
            .binary_search_by(|entry| cmp_stat_labels(entry.labels.as_slice(), slice))
        {
            Ok(index) => {
                self.entries[index].value += value;
            }
            Err(index) => {
                self.entries.insert(
                    index,
                    LabeledFloatSumEntry {
                        labels: labels.into_vec(),
                        value,
                    },
                );
            }
        }
    }

    /// Copies entries from `other` into `self`, reusing existing `Vec<StatLabel>`
    /// allocations when the label sets match.
    pub(crate) fn copy_from(&mut self, other: &Self) {
        let shared = self.entries.len().min(other.entries.len());
        for (dst, src) in self.entries[..shared]
            .iter_mut()
            .zip(&other.entries[..shared])
        {
            if !stat_labels_eq(&dst.labels, &src.labels) {
                dst.labels.clear();
                dst.labels.extend_from_slice(&src.labels);
            }
            dst.value = src.value;
        }
        if other.entries.len() > shared {
            self.entries.extend(other.entries[shared..].iter().cloned());
        } else {
            self.entries.truncate(other.entries.len());
        }
    }

    pub fn sum_matching(&self, required_labels: &[StatLabel]) -> f32 {
        self.entries
            .iter()
            .filter(|entry| {
                required_labels
                    .iter()
                    .all(|required_label| entry.labels.contains(required_label))
            })
            .map(|entry| entry.value)
            .sum()
    }

    pub fn sum_exact(&self, labels: &[StatLabel]) -> f32 {
        let normalized = SmallLabels::from_sorted_iter(labels.iter().copied());
        let slice = normalized.as_slice();

        self.entries
            .binary_search_by(|entry| cmp_stat_labels(entry.labels.as_slice(), slice))
            .map(|index| self.entries[index].value)
            .unwrap_or(0.0)
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

fn intern_string(value: String) -> &'static str {
    static STRINGS: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();
    let mut strings = STRINGS
        .get_or_init(Mutex::default)
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(existing) = strings.get(value.as_str()) {
        return existing;
    }
    let value = Box::leak(value.into_boxed_str());
    strings.insert(value);
    value
}

#[cfg(test)]
#[path = "labels_tests.rs"]
mod tests;
