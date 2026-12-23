//! The tile cache: rendered tiles bounded by their pixel bytes (128 MB by default, landmine #5).
//! Over budget, it drops tiles the view doesn't ask for first, those it can't use before the rest (another document, scale or page colour,
//! oldest first), then the pages furthest from the one being read. Evicted values are handed back
//! so the view can free their GPU textures too.

use crate::colour::PageColour;
use crate::engine::DocId;
use std::collections::{HashMap, HashSet};

/// The tile budget in bytes.
pub const DEFAULT_BUDGET: usize = 128 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TileKey {
    pub doc: DocId,
    /// 0-based page.
    pub page: u32,
    /// Pixels per point × 1000 (the scale bucket).
    pub scale: u32,
    pub colour: PageColour,
    /// Column and row in the page's tile grid.
    pub tile: (u32, u32),
}

/// What the view shows now: tiles of this document, scale and colour near this page stay longest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Focus {
    pub doc: DocId,
    pub page: u32,
    pub scale: u32,
    pub colour: PageColour,
}

struct Entry<T> {
    value: T,
    bytes: usize,
    used: u64,
}

pub struct TileCache<T> {
    /// The budget it was made with.
    least: usize,
    budget: usize,
    wanted: HashSet<TileKey>,
    bytes: usize,
    peak: usize,
    clock: u64,
    entries: HashMap<TileKey, Entry<T>>,
}

impl<T> TileCache<T> {
    pub fn new(budget: usize) -> Self {
        Self {
            least: budget,
            budget,
            wanted: HashSet::new(),
            bytes: 0,
            peak: 0,
            clock: 0,
            entries: HashMap::new(),
        }
    }

    /// The tiles the view asks for now, `bytes` in all: they are the last to go, and the budget grows to hold them
    /// with half as much again, so none pushes out another (a full screen of a 6K display wants over 128 MB).
    pub fn want(&mut self, wanted: HashSet<TileKey>, bytes: usize) {
        self.wanted = wanted;
        self.budget = self.least.max(bytes + bytes / 2);
    }

    /// Bytes held now.
    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// The most bytes ever held at once.
    pub fn peak(&self) -> usize {
        self.peak
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn contains(&self, key: &TileKey) -> bool {
        self.entries.contains_key(key)
    }

    /// The tile, marked as just used.
    pub fn get(&mut self, key: &TileKey) -> Option<&T> {
        self.clock += 1;
        let entry = self.entries.get_mut(key)?;
        entry.used = self.clock;
        Some(&entry.value)
    }

    /// Every tile held for `page` of `doc`, in any scale or colour.
    pub fn page_tiles(&self, doc: DocId, page: u32) -> impl Iterator<Item = (&TileKey, &T)> {
        self.entries
            .iter()
            .filter(move |(k, _)| k.doc == doc && k.page == page)
            .map(|(k, e)| (k, &e.value))
    }

    /// Adds a tile after making room, returning evicted or replaced values for texture cleanup.
    /// A zero-byte or oversized tile is returned immediately, leaving the cache as it was.
    pub fn insert(&mut self, key: TileKey, value: T, bytes: usize, focus: Focus) -> Vec<T> {
        if bytes == 0 || bytes > self.budget {
            return vec![value];
        }
        self.clock += 1;
        let mut evicted = Vec::new();
        if let Some(old) = self.entries.remove(&key) {
            self.bytes -= old.bytes;
            evicted.push(old.value);
        }
        while self.bytes > self.budget - bytes {
            let victim = self
                .entries
                .iter()
                .max_by_key(|(k, e)| {
                    let other =
                        k.doc != focus.doc || k.scale != focus.scale || k.colour != focus.colour;
                    let spare = !self.wanted.contains(k);
                    (spare, other, k.page.abs_diff(focus.page), u64::MAX - e.used)
                })
                .map(|(k, _)| *k);
            let Some(entry) = victim.and_then(|key| self.entries.remove(&key)) else {
                break;
            };
            self.bytes -= entry.bytes;
            evicted.push(entry.value);
        }
        self.entries.insert(
            key,
            Entry {
                value,
                bytes,
                used: self.clock,
            },
        );
        self.bytes += bytes;
        self.peak = self.peak.max(self.bytes);
        evicted
    }

    /// Drops every tile `keep` says no to.
    pub fn retain(&mut self, mut keep: impl FnMut(&TileKey) -> bool) -> Vec<T> {
        let gone: Vec<TileKey> = self.entries.keys().filter(|k| !keep(k)).copied().collect();
        gone.into_iter()
            .filter_map(|k| self.entries.remove(&k))
            .map(|e| {
                self.bytes -= e.bytes;
                e.value
            })
            .collect()
    }

    /// Drops everything (the panel is hidden).
    pub fn clear(&mut self) -> Vec<T> {
        self.bytes = 0;
        self.entries.drain().map(|(_, e)| e.value).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::PageSize;
    use crate::layout::{Layout, Zoom};

    const MB: usize = 1 << 20;

    fn key(doc: u64, page: u32, scale: u32) -> TileKey {
        TileKey {
            doc: DocId::test(doc),
            page,
            scale,
            colour: PageColour::White,
            tile: (0, 0),
        }
    }

    fn focus(page: u32) -> Focus {
        Focus {
            doc: DocId::test(1),
            page,
            scale: 2000,
            colour: PageColour::White,
        }
    }

    #[test]
    fn evicts_furthest_pages_to_stay_in_budget() {
        let mut cache = TileCache::new(40 * MB);
        for page in 0..4 {
            assert_eq!(
                cache.insert(key(1, page, 2000), page, 10 * MB, focus(0)),
                Vec::<u32>::new()
            );
        }
        // reading page 3 now: page 0 is furthest
        let evicted = cache.insert(key(1, 4, 2000), 4, 10 * MB, focus(3));
        assert_eq!(evicted, vec![0]);
        assert_eq!(cache.bytes(), 40 * MB);
        assert_eq!(cache.peak(), 40 * MB);
        assert!(!cache.contains(&key(1, 0, 2000)));
    }

    #[test]
    fn evicts_other_documents_and_scales_first() {
        let mut cache = TileCache::new(30 * MB);
        cache.insert(key(1, 5, 2000), 0, 10 * MB, focus(5));
        cache.insert(key(1, 5, 1000), 1, 10 * MB, focus(5)); // an old zoom
        cache.insert(key(9, 5, 2000), 2, 10 * MB, focus(5)); // a closed reload
        let evicted = cache.insert(key(1, 6, 2000), 3, 15 * MB, focus(5));
        assert_eq!(evicted.len(), 2);
        assert!(evicted.contains(&1) && evicted.contains(&2));
        assert!(cache.contains(&key(1, 5, 2000)));
        assert!(cache.bytes() <= 30 * MB);
    }

    /// compile-10: a full screen of a 6K display wants 141 MB of an A4 document at Fit width. None of it pushes out
    /// another tile of it, or the two would be drawn in turn for ever.
    #[test]
    fn a_view_over_the_budget_keeps_every_tile_it_wants() {
        let a4 = PageSize {
            width: 595.,
            height: 842.,
        };
        let view = (3008., 1692.);
        let layout = Layout::new(&[a4; 9], Zoom::FitWidth, view);
        let bucket = layout.bucket(2.);
        let mut cache = TileCache::new(DEFAULT_BUDGET);
        let (mut most, mut scroll) = (0, 0.);
        while scroll < layout.height - view.1 {
            let page = layout.page_at(scroll) as u32;
            let tiles: Vec<(TileKey, usize)> = layout
                .wanted((0., scroll), view, bucket)
                .iter()
                .map(|t| {
                    let key = TileKey {
                        tile: t.tile,
                        ..key(1, t.page, bucket)
                    };
                    (key, (t.rect.width * t.rect.height * 4) as usize)
                })
                .collect();
            let bytes = tiles.iter().map(|(_, b)| b).sum();
            most = most.max(bytes);
            cache.want(tiles.iter().map(|(k, _)| *k).collect(), bytes);
            for (key, bytes) in &tiles {
                if !cache.contains(key) {
                    let focus = Focus {
                        scale: bucket,
                        ..focus(page)
                    };
                    cache.insert(*key, 0, *bytes, focus);
                }
            }
            assert!(tiles.iter().all(|(k, _)| cache.contains(k)), "at {scroll}");
            scroll += view.1 / 3.;
        }
        assert!(most > DEFAULT_BUDGET, "{most}");
        assert!(cache.peak() <= most * 3 / 2);
    }

    #[test]
    fn ties_go_to_the_least_recently_used() {
        let mut cache = TileCache::new(20 * MB);
        cache.insert(key(1, 2, 2000), 2, 10 * MB, focus(3));
        cache.insert(key(1, 4, 2000), 4, 10 * MB, focus(3));
        cache.get(&key(1, 2, 2000));
        assert_eq!(cache.insert(key(1, 3, 2000), 3, 10 * MB, focus(3)), vec![4]);
    }

    #[test]
    fn rejects_tiles_larger_than_the_budget_without_evicting_usable_tiles() {
        let mut cache = TileCache::new(MB);
        let usable = key(1, 0, 2000);
        cache.insert(usable, 1, MB, focus(0));

        let oversized = key(1, 1, 2000);
        assert_eq!(cache.insert(oversized, 2, MB + 1, focus(0)), vec![2]);
        assert!(!cache.contains(&oversized));
        assert_eq!(cache.insert(usable, 3, usize::MAX, focus(0)), vec![3]);
        assert_eq!(cache.get(&usable), Some(&1));
        assert_eq!(cache.bytes(), MB);
        assert_eq!(cache.peak(), MB);
    }

    #[test]
    fn zero_budget_stores_no_tiles() {
        let mut cache = TileCache::new(0);
        assert_eq!(cache.insert(key(1, 0, 2000), 1, 1, focus(0)), vec![1]);
        assert_eq!(cache.insert(key(1, 1, 2000), 2, 0, focus(0)), vec![2]);
        assert!(cache.is_empty());
    }

    #[test]
    fn replacing_and_clearing_keep_the_count() {
        let mut cache = TileCache::new(100 * MB);
        cache.insert(key(1, 0, 2000), 0, 10 * MB, focus(0));
        assert_eq!(cache.insert(key(1, 0, 2000), 1, 5 * MB, focus(0)), vec![0]);
        assert_eq!(cache.bytes(), 5 * MB);
        assert_eq!(cache.retain(|k| k.page != 0), vec![1]);
        assert_eq!(cache.bytes(), 0);
        cache.insert(key(1, 1, 2000), 2, 5 * MB, focus(0));
        assert_eq!(cache.clear(), vec![2]);
        assert!(cache.is_empty() && cache.bytes() == 0);
        assert_eq!(cache.peak(), 10 * MB);
    }

    #[test]
    fn reload_focus_evicts_old_doc_instead_of_new_doc_tiles() {
        let mut cache = TileCache::new(20 * MB);
        // Fill the cache with tiles from DocId(1).
        cache.insert(key(1, 14, 2000), 10, 10 * MB, focus(14));
        cache.insert(key(1, 15, 2000), 11, 10 * MB, focus(14));
        // Incoming reload (DocId(2)) focuses DocId(2) so its second tile evicts DocId(1), not
        // DocId(2)'s first tile.
        let reload_focus = Focus {
            doc: key(2, 14, 2000).doc,
            page: 14,
            scale: 2000,
            colour: PageColour::White,
        };
        cache.insert(key(2, 14, 2000), 20, 10 * MB, reload_focus);
        cache.insert(key(2, 15, 2000), 21, 10 * MB, reload_focus);
        assert!(cache.contains(&key(2, 14, 2000)));
        assert!(cache.contains(&key(2, 15, 2000)));
    }
}
