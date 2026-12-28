//! Keep large files even when they arrive late. Smaller allocations roll up
//! by directory, without walking or copying the full index at refresh time.
use super::{Builder, Counts, DETAIL_LIMIT as LIMIT, GROUPS, HashMap, Index, Item, NONE};
use std::{cmp::Reverse, collections::BinaryHeap};

const DEPTH: usize = 64;

#[derive(Default, Clone)]
struct Folded {
    allocated: u64,
    logical: u64,
    // Each group is the sum of actual entries, never a division of a total.
    groups: [u64; GROUPS],
    next: usize,
}

impl Folded {
    fn add(&mut self, allocated: u64, logical: u64) {
        let group = &mut self.groups[self.next];
        *group = group.saturating_add(allocated);
        if allocated != 0 {
            self.next = (self.next + 1) % GROUPS;
        }
        self.allocated = self.allocated.saturating_add(allocated);
        self.logical = self.logical.saturating_add(logical);
    }
}

#[derive(Default)]
pub(super) struct Progress {
    files: BinaryHeap<(Reverse<u64>, u32)>,
    folders: HashMap<u32, Folded>,
}

// A missing parent or a cycle in a live NTFS batch must not turn into a
// loop, a duplicate charge or an invented path in the preview.
fn ancestry(mut id: u32, index: &Index, path: &mut Vec<u32>) {
    path.clear();
    while id != 0 {
        if id == NONE || path.len() == DEPTH || !index.nodes[id as usize].dir {
            path.clear();
            return;
        }
        path.push(id);
        id = index.nodes[id as usize].parent;
    }
}

impl Progress {
    pub(super) fn add(&mut self, mut id: u32, index: &Index) {
        let node = &index.nodes[id as usize];
        if node.dir && node.allocated == 0 && node.logical == 0 {
            return;
        }
        if !node.dir && node.allocated > 0 {
            let entry = (Reverse(node.allocated), id);
            if self.files.len() < LIMIT / 2 {
                self.files.push(entry);
                return;
            }
            if entry < *self.files.peek().unwrap() {
                id = std::mem::replace(&mut *self.files.peek_mut().unwrap(), entry).1;
            }
        }
        let n = &index.nodes[id as usize];
        let folder = if n.dir { id } else { n.parent };
        self.folders
            .entry(folder)
            .or_default()
            .add(n.allocated, n.logical);
        if self.folders.len() > LIMIT {
            self.compact(index);
        }
    }

    fn compact(&mut self, index: &Index) {
        // Leave room for later branches. Keep the larger buckets and move
        // the remainder to a retained ancestor or their top-level folder.
        let mut entries = std::mem::take(&mut self.folders)
            .into_iter()
            .collect::<Vec<_>>();
        entries.sort_unstable_by_key(|(id, data)| (Reverse(data.allocated), *id));
        let mut path = Vec::new();
        for (i, (id, data)) in entries.into_iter().enumerate() {
            if i < LIMIT / 2 {
                self.folders.insert(id, data);
                continue;
            }
            ancestry(id, index, &mut path);
            let fallback = if self.folders.len() < LIMIT * 3 / 4 {
                path.last().copied().unwrap_or(0)
            } else {
                0
            };
            let parent = path
                .iter()
                .find(|p| self.folders.contains_key(p))
                .copied()
                .unwrap_or(fallback);
            self.folders
                .entry(parent)
                .or_default()
                .add(data.allocated, data.logical);
        }
    }

    fn snapshot(&self, source: &Index) -> Index {
        let mut b = Builder::new(source.root.clone(), 16 << 20);
        let mut entries = self
            .folders
            .iter()
            .map(|(&id, data)| (id, data.clone()))
            .collect::<Vec<_>>();
        for &(Reverse(size), id) in &self.files {
            let mut file = Folded::default();
            file.add(size, source.nodes[id as usize].logical);
            entries.push((id, file));
        }
        entries.sort_unstable_by_key(|(id, data)| (Reverse(data.allocated), *id));
        let mut path = Vec::new();
        let mut groups = HashMap::<u32, [u64; GROUPS]>::new();
        for (id, data) in entries {
            let node = &source.nodes[id as usize];
            let file = !node.dir && node.parent != NONE;
            ancestry(if file { node.parent } else { id }, source, &mut path);
            // An unresolved parent leaves an empty chain, just like the root.
            // Charge its bytes to a group until the real path is known.
            if file && (node.parent == 0 || !path.is_empty()) {
                path.insert(0, id);
            }
            let mut parent = 0;
            for &part in path.iter().rev() {
                let key = u64::from(part);
                if let Some(&slot) = b.ids.get(&key) {
                    parent = slot;
                    continue;
                }
                if b.ids.len() == LIMIT {
                    break;
                }
                let n = &source.nodes[part as usize];
                if !b.add(Item {
                    id: key,
                    parent: if parent == 0 { 0 } else { u64::from(n.parent) },
                    name: source.name(part).to_owned(),
                    dir: n.dir,
                    allocated: 0,
                    logical: 0,
                }) {
                    break;
                }
                parent = b.ids[&key];
            }
            let bucket = &mut b.index.nodes[parent as usize];
            bucket.allocated = bucket.allocated.saturating_add(data.allocated);
            bucket.logical = bucket.logical.saturating_add(data.logical);
            if bucket.dir && data.allocated > 0 {
                let parts = groups.entry(parent).or_default();
                for (i, part) in data.groups.into_iter().enumerate() {
                    let dst = &mut parts[(id as usize + i) % GROUPS];
                    *dst = dst.saturating_add(part);
                }
            }
        }
        let mut index = b
            .finish(Counts::default(), || Ok(()))
            .expect("bounded preview");
        for (id, parts) in groups {
            let mut parts = parts.into_iter().filter(|n| *n > 0).collect::<Vec<_>>();
            parts.sort_unstable_by(|a, b| b.cmp(a));
            index.groups.insert(id, parts);
        }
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
    fn late_heavy_branches_and_flat_groups_survive_compaction() {
        let mut b = Builder::new("demo".into(), 32 << 20);
        b.track_progress();
        for id in 1..=3000 {
            b.add(item(id, 0, true));
            b.add(item(id + 3000, id, false));
        }
        b.add(item(6001, 0, true));
        b.add(item(6002, 6001, true));
        for id in 6003..7003 {
            b.add(item(id, 6002, false));
        }
        let mut large = item(7003, 6002, false);
        large.allocated = 1 << 30;
        b.add(large);
        let p = b.preview().unwrap();
        assert!(p.nodes.len() <= LIMIT + 1);
        let first = p.children(0)[0];
        assert_eq!(p.name(first), "entry-6001");
        let second = p.children(first)[0];
        assert_eq!(p.nodes[second as usize].allocated, (1 << 30) + 1000 * 4096);
        assert_eq!(p.name(p.children(second)[0]), "entry-7003");
        assert_eq!(p.detail(second).1.iter().sum::<u64>(), 1000 * 4096);
        let full = b.finish(Counts::default(), || Ok(())).unwrap();
        assert_eq!(p.nodes[0].allocated, full.nodes[0].allocated);
        assert_eq!(p.nodes[0].logical, full.nodes[0].logical);
        assert!(
            full.detail(full.children(full.children(0)[0])[0])
                .1
                .is_empty()
        );
    }
    #[test]
    fn preview_paths_keep_full_components_and_wait_for_parents() {
        let mut b = Builder::new("demo".into(), 16 << 20);
        b.track_progress();
        let mut file = item(3, 2, false);
        file.name = format!("{}.dat", "名".repeat(160));
        let name = file.name.clone();
        b.add(file);
        let pending = b.preview().unwrap();
        assert!(pending.children(0).is_empty());
        assert_eq!(pending.detail(0).1, &[4096]);
        b.add(item(2, 1, true));
        assert!(b.preview().unwrap().children(0).is_empty());
        b.add(item(1, 0, true));
        let resolved = b.preview().unwrap();
        let folder = resolved.children(resolved.children(0)[0])[0];
        let path = resolved.path(resolved.children(folder)[0]);
        assert_eq!(
            path,
            std::path::Path::new("demo")
                .join("entry-1")
                .join("entry-2")
                .join(name)
        );
        assert_eq!(resolved.nodes[0].allocated, 4096);
        assert!(resolved.detail(0).1.is_empty());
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
