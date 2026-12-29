//! One-shot storage analysis. No global index, sampling hooks or path logging.
mod layout;
// The raw scanner must stay out of the application and privileged service
// until the monitored disposable-volume trials have passed.
#[cfg(test)]
mod mft;
mod preview;
mod walk;
use crate::util::{from_wide, wide};
pub use layout::{fast, fast_parallel};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::PathBuf};
pub use walk::{ordinary, ordinary_observed};
use windows::{
    Win32::{
        Storage::FileSystem::*,
        System::{
            SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX},
            Threading::*,
        },
    },
    core::PCWSTR,
};
pub type Result<T> = std::result::Result<T, u32>;
fn code(err: windows::core::Error) -> u32 {
    err.code().0 as u32 & 0xffff
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Volume {
    pub guid: String,
    pub serial: u32,
}
#[derive(Clone, Debug, Default)]
pub struct Drive {
    pub letter: char,
    pub total: u64,
    pub free: u64,
    pub label: String,
    pub ntfs: Option<Volume>,
}
impl Drive {
    pub fn read(letter: char) -> Result<Self> {
        if !letter.is_ascii_uppercase() {
            return Err(87);
        }
        let path = wide(&format!("{letter}:\\"));
        let root = PCWSTR(path.as_ptr());
        if !matches!(unsafe { GetDriveTypeW(root) }, 2 | 3) {
            return Err(50);
        }
        let mut fs = [0u16; 32];
        let mut name = [0; 261];
        let mut serial = 0;
        let mut total = 0;
        let mut free = 0;
        let mut guid = [0u16; 64];
        unsafe {
            GetDiskFreeSpaceExW(root, None, Some(&mut total), Some(&mut free)).map_err(code)?;
            GetVolumeInformationW(
                root,
                Some(&mut name),
                Some(&mut serial),
                None,
                None,
                Some(&mut fs),
            )
            .map_err(code)?;
        }
        let ntfs = (from_wide(&fs) == "NTFS"
            && unsafe { GetVolumeNameForVolumeMountPointW(root, &mut guid) }.is_ok())
        .then(|| Volume {
            guid: from_wide(&guid),
            serial,
        });
        Ok(Self {
            letter,
            total,
            free,
            label: from_wide(&name),
            ntfs,
        })
    }
}
/// Intended only for a dedicated, short-lived scanning thread.
pub fn background() {
    unsafe {
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_MODE_BACKGROUND_BEGIN);
    }
}
pub fn memory_budget() -> usize {
    let mut m = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    if unsafe { GlobalMemoryStatusEx(&mut m) }.is_err() {
        return 32 << 20;
    }
    ((m.ullAvailPhys / 4).min(1 << 30)) as usize
}
/// Only the metadata below may cross the scan pipe.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Item {
    pub id: u64,
    pub parent: u64,
    pub name: String,
    pub dir: bool,
    pub allocated: u64,
    pub logical: u64,
}
#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Counts {
    pub skipped: u64,
    pub aliases: u64,
    pub limited: bool,
}
pub const NONE: u32 = u32::MAX;
const DETAIL_LIMIT: usize = 1024;
const GROUPS: usize = 16;
#[derive(Default, Debug)]
pub struct Node {
    pub parent: u32,
    // Sibling links during construction, then a range in Index::children.
    first: u32,
    next: u32,
    pub dir: bool,
    pub allocated: u64,
    pub logical: u64,
    start: u32,
    len: u32,
}
#[derive(Default, Debug)]
pub struct Index {
    pub root: String,
    pub nodes: Vec<Node>,
    names: String,
    children: Vec<u32>,
    pub files: Vec<u32>,
    pub types: Vec<(String, u64, u64)>,
    pub counts: Counts,
    pub file_count: u64,
    groups: HashMap<u32, Vec<u64>>,
}
impl Index {
    /// Bounded, descending detail and the remaining allocations. The list
    /// and navigation still have access to all individual children.
    pub fn detail(&self, id: u32) -> (&[u32], &[u64]) {
        let children = self.children(id);
        (
            &children[..children.len().min(DETAIL_LIMIT)],
            self.groups.get(&id).map_or(&[], Vec::as_slice),
        )
    }
    pub fn name(&self, id: u32) -> &str {
        let n = &self.nodes[id as usize];
        &self.names[n.start as usize..(n.start + n.len) as usize]
    }
    pub fn path(&self, mut id: u32) -> PathBuf {
        let mut parts = Vec::new();
        while id != 0 {
            parts.push(self.name(id));
            id = self.nodes[id as usize].parent;
        }
        let mut path = PathBuf::from(&self.root);
        path.extend(parts.into_iter().rev());
        path
    }
    pub fn children(&self, id: u32) -> &[u32] {
        let n = &self.nodes[id as usize];
        if !n.dir || n.first == NONE || n.next == NONE {
            return &[];
        }
        self.children
            .get(n.first as usize..n.next as usize)
            .unwrap_or_default()
    }
}
pub struct Builder {
    index: Index,
    ids: HashMap<u64, u32>,
    last_parent: (u64, u32),
    remaining: usize,
    preview: Option<preview::Progress>,
}
impl Builder {
    pub fn new(root: String, budget: usize) -> Self {
        let root_node = Node {
            dir: true,
            first: NONE,
            next: NONE,
            ..Default::default()
        };
        Self {
            index: Index {
                root,
                nodes: vec![root_node],
                ..Default::default()
            },
            ids: HashMap::new(),
            last_parent: (0, 0),
            remaining: budget.saturating_sub(4 << 20),
            preview: None,
        }
    }
    pub fn files(&self) -> u64 {
        self.index.file_count
    }
    fn slot(&mut self, id: u64) -> u32 {
        if id == 0 {
            return 0;
        }
        *self.ids.entry(id).or_insert_with(|| {
            let n = self.index.nodes.len() as u32;
            self.index.nodes.push(Node {
                first: NONE,
                next: NONE,
                parent: NONE,
                ..Default::default()
            });
            n
        })
    }
    pub fn add(&mut self, item: Item) -> bool {
        if item.id == 0
            || item.id == item.parent
            || item.name.is_empty()
            || item.name == "."
            || item.name == ".."
            || item.name.contains(['/', '\\', ':', '\0'])
        {
            self.index.counts.skipped += 1;
            return true;
        }
        // Include spare capacity, hash growth, projections and the traversal queue.
        // Usually even two new slots fit. Only probe before insertion near
        // the limit, where a rejected item must not leave a placeholder.
        let charge = item.name.len() * 2 + 16;
        const SLOT: usize = 192;
        if charge + 2 * SLOT > self.remaining {
            let slots = usize::from(!self.ids.contains_key(&item.id))
                + usize::from(item.parent != 0 && !self.ids.contains_key(&item.parent));
            if charge + slots * SLOT > self.remaining {
                self.index.counts.limited = true;
                return false;
            }
        }
        let before = self.ids.len();
        let i = self.slot(item.id);
        if self.index.nodes[i as usize].parent != NONE {
            self.index.counts.aliases += 1;
            return true;
        }
        // Node numbers stay stable even when the vectors grow or a missing
        // parent arrives later. Siblings can share a single parent lookup.
        if self.last_parent.0 != item.parent {
            self.last_parent = (item.parent, self.slot(item.parent));
        }
        let parent = self.last_parent.1;
        self.remaining -= charge + (self.ids.len() - before) * SLOT;
        let p = &mut self.index.nodes[parent as usize];
        let next = std::mem::replace(&mut p.first, i);
        let start = self.index.names.len() as u32;
        self.index.names.push_str(&item.name);
        self.index.nodes[i as usize] = Node {
            parent,
            first: self.index.nodes[i as usize].first,
            next,
            dir: item.dir,
            allocated: item.allocated,
            logical: item.logical,
            start,
            len: item.name.len() as u32,
        };
        self.index.file_count += u64::from(!item.dir);
        if let Some(preview) = &mut self.preview {
            preview.add(i, &self.index);
        }
        true
    }
    pub fn finish(self, counts: Counts, mut check: impl FnMut() -> Result<()>) -> Result<Index> {
        let Self { mut index, ids, .. } = self;
        drop(ids);
        index.counts.skipped += counts.skipped;
        index.counts.aliases += counts.aliases;
        index.counts.limited |= counts.limited;
        // Only walk nodes reachable from the root. Missing parents and cycles
        // are possible on a live volume. The reverse order is bottom-up.
        let mut order = Vec::with_capacity(index.nodes.len());
        order.push(0u32);
        let mut offset = 0usize;
        let mut types = HashMap::<String, (u64, u64)>::new();
        let mut last_extension = String::new();
        let mut last_lowercase = String::new();
        while offset < order.len() {
            if offset.is_multiple_of(2048) {
                check()?
            }
            let id = order[offset];
            offset += 1;
            let node = &index.nodes[id as usize];
            if node.dir {
                let mut n = node.first;
                let start = order.len();
                while n != NONE {
                    if order.len().is_multiple_of(2048) {
                        check()?;
                    }
                    order.push(n);
                    n = index.nodes[n as usize].next;
                }
                index.nodes[id as usize].first = start as u32;
                index.nodes[id as usize].next = order.len() as u32;
            } else {
                index.files.push(id);
                let raw_extension = index
                    .name(id)
                    .rsplit_once('.')
                    .filter(|(base, s)| !base.is_empty() && s.len() <= 32)
                    .map(|(_, s)| s)
                    .unwrap_or("");
                // Directory listings usually contain runs of the same suffix.
                // Avoid allocating and lowercasing every name in those runs.
                if last_extension != raw_extension {
                    last_extension.clear();
                    last_extension.push_str(raw_extension);
                    last_lowercase = raw_extension.to_lowercase();
                }
                let ext = last_lowercase.as_str();
                let key = if types.len() >= 8192 && !types.contains_key(ext) {
                    "…"
                } else {
                    ext
                };
                if let Some(total) = types.get_mut(key) {
                    total.0 = total.0.saturating_add(node.allocated);
                    total.1 = total.1.saturating_add(node.logical);
                } else {
                    types.insert(key.to_owned(), (node.allocated, node.logical));
                }
            }
        }
        index.counts.skipped += (index.nodes.len() - order.len()) as u64;
        for (pos, &id) in order[1..].iter().rev().enumerate() {
            if pos.is_multiple_of(2048) {
                check()?
            }
            let n = &index.nodes[id as usize];
            let (parent, a, l) = (n.parent, n.allocated, n.logical);
            let p = &mut index.nodes[parent as usize];
            p.allocated = p.allocated.saturating_add(a);
            p.logical = p.logical.saturating_add(l);
        }
        index.types = types.into_iter().map(|(s, (a, l))| (s, a, l)).collect();
        index.types.sort_unstable_by_key(|t| std::cmp::Reverse(t.1));
        let rank = |&id: &u32| (std::cmp::Reverse(index.nodes[id as usize].allocated), id);
        // Sort while still on the worker. Opening even a huge directory on
        // the UI thread then only needs a slice, without copying the rows.
        let mut pos = 0usize;
        while pos < order.len() {
            if pos.is_multiple_of(2048) {
                check()?;
            }
            let dir = &index.nodes[order[pos] as usize];
            if dir.dir {
                let id = order[pos];
                let children = &mut order[dir.first as usize..dir.next as usize];
                children.sort_unstable_by_key(rank);
                if let Some(tail) = children.get(DETAIL_LIMIT..).filter(|v| !v.is_empty()) {
                    let mut groups = vec![0u64; GROUPS];
                    for (i, &child) in tail.iter().enumerate() {
                        if i.is_multiple_of(2048) {
                            check()?;
                        }
                        let sum = &mut groups[i % GROUPS];
                        *sum = sum.saturating_add(index.nodes[child as usize].allocated);
                    }
                    groups.retain(|n| *n > 0);
                    if !groups.is_empty() {
                        index.groups.insert(id, groups);
                    }
                }
            }
            pos += 1;
        }
        index.children = order;
        if index.files.len() > 1000 {
            index.files.select_nth_unstable_by_key(1000, rank);
            index.files.truncate(1000);
            index.files.shrink_to_fit()
        }
        index.files.sort_unstable_by_key(rank);
        // The live index needs only populated storage. Construction vectors can
        // grow geometrically and otherwise retain a large unused tail for as
        // long as the report stays open in the UI.
        index.nodes.shrink_to_fit();
        index.names.shrink_to_fit();
        index.children.shrink_to_fit();
        index.files.shrink_to_fit();
        index.types.shrink_to_fit();
        for (name, _, _) in &mut index.types {
            name.shrink_to_fit();
        }
        check()?;
        Ok(index)
    }
}
#[cfg(test)]
mod tests;
