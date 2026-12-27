//! Bounded, transient directory detail. Every accepted allocation is charged
//! once, even after the detail budget fills. No full-index cloning or sorting.
use super::{Builder, Counts, HashMap, Index, Item, NONE};

const LIMIT: usize = 1024;
const DEPTH: usize = 64;

#[derive(Default)]
pub(super) struct Progress {
    own: HashMap<u32, (u64, u64)>,
}
impl Progress {
    pub(super) fn add(&mut self, id: u32, index: &Index) {
        let n = &index.nodes[id as usize];
        // Reserve half the slots for directories discovered later in the walk.
        let retain = self.own.len() < if n.dir { LIMIT } else { LIMIT / 2 };
        let mut bucket = id;
        if !retain && !self.own.contains_key(&id) {
            bucket = n.parent;
            for _ in 0..DEPTH {
                if bucket == NONE || bucket == 0 {
                    bucket = 0;
                    break;
                }
                if self.own.contains_key(&bucket) {
                    break;
                }
                // Fast NTFS batches may name a child before its parent.
                if self.own.len() < LIMIT {
                    self.own.insert(bucket, (0, 0));
                    break;
                }
                bucket = index.nodes[bucket as usize].parent;
            }
            if !self.own.contains_key(&bucket) {
                bucket = 0;
            }
        }
        let total = self.own.entry(bucket).or_default();
        total.0 = total.0.saturating_add(n.allocated);
        total.1 = total.1.saturating_add(n.logical);
    }
    fn snapshot(&self, source: &Index) -> Index {
        let mut b = Builder::new(source.root.clone(), 16 << 20);
        // Stable IDs break equal-size ties deterministically across snapshots.
        let mut ids = self.own.keys().copied().collect::<Vec<_>>();
        ids.sort_unstable();
        for id in ids {
            let (allocated, logical) = self.own[&id];
            let n = &source.nodes[id as usize];
            if id == 0 || source.name(id).is_empty() {
                b.index.nodes[0].allocated = b.index.nodes[0].allocated.saturating_add(allocated);
                b.index.nodes[0].logical = b.index.nodes[0].logical.saturating_add(logical);
                continue;
            }
            let mut cursor = n.parent;
            let mut parent = 0;
            // Validate the entire short ancestry before linking. Live-volume
            // cycles, absent parents and deep chains remain at the root.
            for _ in 0..DEPTH {
                if cursor == 0 {
                    break;
                }
                if cursor == NONE || cursor == id {
                    parent = 0;
                    break;
                }
                let ancestor = &source.nodes[cursor as usize];
                if parent == 0
                    && ancestor.dir
                    && !source.name(cursor).is_empty()
                    && self.own.contains_key(&cursor)
                {
                    parent = cursor;
                }
                cursor = ancestor.parent;
            }
            if cursor != 0 {
                parent = 0;
            }
            b.add(Item {
                id: id as u64 + 1,
                parent: if parent == 0 { 0 } else { parent as u64 + 1 },
                name: source.name(id).chars().take(128).collect(),
                dir: n.dir,
                allocated,
                logical,
            });
        }
        let mut index = b
            .finish(Counts::default(), || Ok(()))
            .expect("bounded preview");
        index.file_count = source.file_count;
        index
    }
}
impl Builder {
    /// Enable before accepting items. The preview has at most 1,025 buckets.
    pub fn track_progress(&mut self) {
        debug_assert!(self.index.nodes.len() == 1);
        self.preview = Some(Progress::default());
    }
    pub fn preview(&self) -> Option<Index> {
        self.preview.as_ref().map(|p| p.snapshot(&self.index))
    }
}

#[cfg(test)]
mod tests {
    use super::{Builder, Counts, Item, LIMIT};
    fn item(id: u64, parent: u64, dir: bool) -> Item {
        Item {
            id,
            parent,
            dir,
            name: format!("entry-{id}"),
            allocated: if dir { 0 } else { 4096 },
            logical: if dir { 0 } else { 30 },
        }
    }
    #[test]
    fn bounded_detail_keeps_every_byte_and_continues_growing() {
        let mut b = Builder::new("demo".into(), 32 << 20);
        b.track_progress();
        b.add(item(1, 0, true));
        for id in 2..10_002 {
            assert!(b.add(item(id, 1, false)));
        }
        let a = b.preview().unwrap();
        assert!(a.nodes.len() <= LIMIT + 2);
        assert_eq!(a.nodes[0].allocated, 10_000 * 4096);
        assert_eq!(a.nodes[a.children(0)[0] as usize].allocated, 10_000 * 4096);
        b.add(item(20_000, 0, true));
        b.add(item(20_001, 20_000, false));
        let p = b.preview().unwrap();
        assert_eq!(p.children(0).len(), 2);
        assert_eq!(p.nodes[0].allocated, 10_001 * 4096);
        let full = b.finish(Counts::default(), || Ok(())).unwrap();
        assert_eq!(full.nodes[0].allocated, p.nodes[0].allocated);
    }
    #[test]
    fn late_parents_aliases_and_cycles_do_not_duplicate_bytes() {
        let mut b = Builder::new("demo".into(), 16 << 20);
        b.track_progress();
        b.add(item(3, 2, false));
        assert_eq!(b.preview().unwrap().nodes[0].allocated, 4096);
        b.add(item(3, 0, false));
        b.add(item(2, 0, true));
        let p = b.preview().unwrap();
        assert_eq!(p.children(0).len(), 1);
        assert_eq!(p.nodes[0].allocated, 4096);
        b.add(item(4, 5, true));
        b.add(item(5, 4, true));
        b.add(item(6, 4, false));
        assert_eq!(b.preview().unwrap().nodes[0].allocated, 8192);
    }
}
