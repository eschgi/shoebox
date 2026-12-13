//! Photos and videos that look alike: each item's vector, once made, is compared with those of every item compared
//! before it, so that each two are compared once, and the pairs closer than the loosest setting are kept. A photo is
//! compared with photos, a video with videos of about its length. The vectors stay in memory while the indexer works:
//! 1 KB an item, 100 MB for 100,000.

use std::collections::HashMap;

use super::embedding::{self, DIMENSIONS};
use crate::model::ItemKind;

/// The farthest apart two items are kept as looking alike: the loosest setting's distance.
pub(crate) const LOOSEST: f32 = 0.12;
/// At most this many of the closest are kept for an item, as Immich keeps 64: a thousand photos of a white wall are
/// not a million pairs.
const NEAREST: usize = 64;

/// An item's vector, as compared.
#[derive(Debug, Clone)]
pub(crate) struct Entry {
    pub id: i64,
    pub kind: ItemKind,
    pub duration_ms: Option<u64>,
    pub vector: Vec<i8>,
    pub norm: f32,
    /// Compared with every item compared before it.
    pub compared: bool,
}

impl Entry {
    pub(crate) fn new(id: i64, kind: ItemKind, duration_ms: Option<u64>, vector: Vec<i8>, compared: bool) -> Entry {
        let norm = embedding::norm(&vector);
        Entry {
            id,
            kind,
            duration_ms,
            vector,
            norm,
            compared,
        }
    }
}

/// The vectors of the items, by their ids.
#[derive(Debug, Default)]
pub(crate) struct Index {
    entries: Vec<Entry>,
    positions: HashMap<i64, usize>,
}

impl Index {
    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    /// Adds an item's vector, or puts a new one in its place.
    pub(crate) fn put(&mut self, entry: Entry) {
        if entry.vector.len() != DIMENSIONS {
            self.remove(entry.id);
            return;
        }
        match self.positions.get(&entry.id) {
            Some(&position) => self.entries[position] = entry,
            None => {
                self.positions.insert(entry.id, self.entries.len());
                self.entries.push(entry);
            }
        }
    }

    pub(crate) fn remove(&mut self, id: i64) {
        let Some(position) = self.positions.remove(&id) else {
            return;
        };
        self.entries.swap_remove(position);
        if let Some(moved) = self.entries.get(position) {
            self.positions.insert(moved.id, position);
        }
    }

    pub(crate) fn mark_compared(&mut self, id: i64) {
        if let Some(&position) = self.positions.get(&id) {
            self.entries[position].compared = true;
        }
    }

    /// The items within [`LOOSEST`] of each of `ids`, at most [`NEAREST`] each, as `(first, second, distance)` with the
    /// smaller id first: compared with every item compared before, and with those of `ids` before it.
    pub(crate) fn compare(
        &self,
        ids: &[i64],
        workers: usize,
        keep_going: &(dyn Fn() -> bool + Sync),
    ) -> Vec<Option<Vec<(i64, i64, f32)>>> {
        let order: HashMap<i64, usize> = ids.iter().enumerate().map(|(index, &id)| (id, index)).collect();
        crate::indexer::parallel(ids, workers, false, keep_going, &|&id: &i64| {
            let Some(&position) = self.positions.get(&id) else {
                return Vec::new();
            };
            let entry = &self.entries[position];
            let before = order[&id];
            let mut found: Vec<(i64, f32)> = self
                .entries
                .iter()
                .filter(|other| {
                    other.id != id
                        && (other.compared || order.get(&other.id).is_some_and(|&index| index < before))
                        && alike_kinds(entry, other)
                })
                .filter_map(|other| {
                    let norms = entry.norm * other.norm;
                    if norms == 0.0 {
                        return None;
                    }
                    let distance = 1.0 - embedding::dot(&entry.vector, &other.vector) as f32 / norms;
                    (distance <= LOOSEST).then_some((other.id, distance.max(0.0)))
                })
                .collect();
            found.sort_by(|a, b| a.1.total_cmp(&b.1));
            found.truncate(NEAREST);
            found
                .into_iter()
                .map(|(other, distance)| (id.min(other), id.max(other), distance))
                .collect()
        })
    }
}

/// A photo with a photo, a video with a video of about its length: within a second, or 2 % of the longer one.
fn alike_kinds(a: &Entry, b: &Entry) -> bool {
    if a.kind != b.kind {
        return false;
    }
    match (a.kind, a.duration_ms, b.duration_ms) {
        (ItemKind::Video, Some(first), Some(second)) => first.abs_diff(second) <= 1000.max(first.max(second) / 50),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vector(seed: usize, noise: usize) -> Vec<i8> {
        (0..DIMENSIONS)
            .map(|index| {
                let base = ((index * 7919 + seed * 104_729) % 255) as i32 - 127;
                let wobble = if noise == 0 {
                    0
                } else {
                    ((index * 31 + noise) % 7) as i32 - 3
                };
                (base + wobble).clamp(-127, 127) as i8
            })
            .collect()
    }

    fn entry(id: i64, kind: ItemKind, duration_ms: Option<u64>, vector: Vec<i8>, compared: bool) -> Entry {
        Entry::new(id, kind, duration_ms, vector, compared)
    }

    #[test]
    fn finds_each_pair_once_and_only_of_the_same_kind() {
        let mut index = Index::default();
        index.put(entry(1, ItemKind::Photo, None, vector(1, 0), true));
        index.put(entry(2, ItemKind::Photo, None, vector(2, 0), true));
        index.put(entry(3, ItemKind::Photo, None, vector(1, 5), false));
        index.put(entry(4, ItemKind::Photo, None, vector(1, 9), false));
        index.put(entry(5, ItemKind::Video, Some(10_000), vector(1, 0), false));
        index.put(entry(6, ItemKind::Video, Some(10_100), vector(1, 3), false));
        index.put(entry(7, ItemKind::Video, Some(30_000), vector(1, 0), false));
        let found = index.compare(&[3, 4, 5, 6, 7], 2, &|| true);
        let pairs: Vec<Vec<(i64, i64)>> = found
            .into_iter()
            .map(|found| found.unwrap().into_iter().map(|(a, b, _)| (a, b)).collect())
            .collect();
        assert_eq!(pairs[0], vec![(1, 3)]);
        // 4 meets 3, which came before it in the same batch, and 1; never 2, nor a video.
        let mut fourth = pairs[1].clone();
        fourth.sort();
        assert_eq!(fourth, vec![(1, 4), (3, 4)]);
        assert!(pairs[2].is_empty());
        // A video of about the same length, not one three times as long.
        assert_eq!(pairs[3], vec![(5, 6)]);
        assert!(pairs[4].is_empty());
    }

    #[test]
    fn puts_and_removes_by_id() {
        let mut index = Index::default();
        for id in 1..=3 {
            index.put(entry(id, ItemKind::Photo, None, vector(id as usize, 0), true));
        }
        index.remove(1);
        index.put(entry(3, ItemKind::Photo, None, vector(9, 0), false));
        assert_eq!(index.len(), 2);
        index.put(entry(2, ItemKind::Photo, None, Vec::new(), false));
        assert_eq!(index.len(), 1);
        index.mark_compared(3);
        assert!(index.entries[index.positions[&3]].compared);
    }
}
