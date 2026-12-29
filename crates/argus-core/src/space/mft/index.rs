use super::{
    super::{Counts, Item},
    BAD, MASK, Result,
    device::{Device, Reader},
    record::{self, Record},
    require,
    table::Table,
};
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct Page {
    pub first: u64,
    pub records: u64,
    pub items: Vec<Item>,
    parents: Vec<u64>,
    root: Option<u64>,
    claimed: Vec<(u64, (u64, u64))>,
    observed: Vec<(u64, (u64, u64))>,
    counts: Counts,
}

impl Page {
    pub fn parse<D: Device>(
        reader: &mut Reader<D>,
        table: &Table,
        first: u64,
        b: &mut [u8],
    ) -> Result<Self> {
        let geo = reader.geo;
        require(!b.is_empty() && b.len().is_multiple_of(geo.record as usize))?;
        let mut page = Page {
            first,
            ..Default::default()
        };
        for bytes in b.chunks_exact_mut(geo.record as usize) {
            if page.records.is_multiple_of(128) {
                reader.control.check()?;
            }
            let n = page.first + page.records;
            page.records += 1;
            let entry = record::parse(bytes, n, geo)?;
            require(table.used(n)? == entry.is_some())?;
            let Some(mut entry) = entry else { continue };
            if entry.base != 0 {
                require(
                    !entry.attrs.is_empty()
                        && entry.attrs.iter().all(|a| a.key.kind != record::LIST),
                )?;
                page.observed
                    .push((entry.id, (entry.base, record::revision(bytes))));
                continue;
            }
            let claims = reader.resolve(&mut entry, Some(table))?;
            page.claimed
                .extend(claims.into_iter().map(|(id, rev)| (id, (entry.id, rev))));
            page.add(reader, table, entry)?;
            require(page.parents.len() <= 65536 && page.claimed.len() <= 65536)?;
        }
        Ok(page)
    }
    fn add<D: Device>(
        &mut self,
        reader: &mut Reader<D>,
        table: &Table,
        entry: Record,
    ) -> Result<()> {
        let (id, dir, links) = (entry.id, entry.dir, entry.links);
        let number = id & MASK;
        let mut contents = entry.contents(reader)?;
        if number == 0 {
            let data = contents.data.ok_or(BAD)?;
            require(
                id == table.id
                    && !dir
                    && data.runs == table.runs
                    && data.valid == reader.geo.valid
                    && contents.bitmap == table.bitmap,
            )?;
        }
        let names = &mut contents.names;
        if (12..16).contains(&number)
            && names.is_empty()
            && links == 0
            && contents.logical == 0
            && contents.allocated == 0
        {
            // NTFS reserves these FILE slots even without a directory entry.
            self.counts.skipped += 1;
            return Ok(());
        }
        require(!names.is_empty() && links > 0)?;
        names.sort_unstable_by(|a, b| (a.parent, &a.name).cmp(&(b.parent, &b.name)));
        require(
            names
                .windows(2)
                .all(|p| p[0].parent != p[1].parent || p[0].name != p[1].name),
        )?;
        for group in names.chunk_by(|a, b| a.parent == b.parent) {
            let count = |ns| group.iter().filter(|link| link.namespace == ns).count();
            require(count(2) <= count(1))?;
        }
        let all = names.len();
        names.retain(|n| n.namespace != 2);
        require(!names.is_empty() && (links == names.len() || links == all))?;
        if number == 5 {
            require(dir && names.len() == 1 && names[0].parent == id)?;
            self.root = Some(id);
            return Ok(());
        }
        require(!dir || names.len() == 1)?;
        self.counts.aliases += names.len() as u64 - 1;
        // Also validate parents of hard links which don't get a second row.
        self.parents.extend(names.iter().map(|n| n.parent));
        let chosen = names.iter().position(|n| n.namespace != 0).unwrap_or(0);
        let name = names.swap_remove(chosen);
        self.items.push(Item {
            id,
            dir,
            parent: if name.parent & MASK == 5 {
                0
            } else {
                name.parent
            },
            name: name.name,
            logical: contents.logical,
            allocated: contents.allocated,
        });
        Ok(())
    }
}

// The ordinary Builder can tolerate orphans. A raw scan must instead prove
// every referenced directory exists with the same sequence and reaches root.
#[derive(Default)]
pub(super) struct Audit {
    next: u64,
    dirs: HashMap<u64, u64>,
    root: Option<u64>,
    claims: HashMap<u64, (u64, u64)>,
    observations: HashMap<u64, (u64, u64)>,
    counts: Counts,
    logical: u64,
    allocated: u64,
    name_bytes: u32,
}
impl Audit {
    pub fn accept(&mut self, p: &Page) -> Result<()> {
        require(p.first == self.next && p.records > 0)?;
        self.next += p.records;
        if let Some(root) = p.root {
            require(self.root.replace(root).is_none())?;
            self.dirs.insert(root, root);
        }
        for &id in &p.parents {
            self.dirs.entry(id).or_default();
        }
        for item in &p.items {
            // Builder stores UTF-8 offsets in u32, even in full mode.
            self.name_bytes = self
                .name_bytes
                .checked_add(item.name.len() as u32)
                .ok_or(8u32)?;
            if item.dir {
                // Zero denotes an edge to root in the public Item.
                let parent = if item.parent == 0 {
                    u64::MAX
                } else {
                    item.parent
                };
                require(self.dirs.insert(item.id, parent).unwrap_or(0) == 0)?;
            }
            self.logical = self.logical.checked_add(item.logical).ok_or(BAD)?;
            self.allocated = self.allocated.checked_add(item.allocated).ok_or(BAD)?;
        }
        for (pairs, map) in [
            (&p.claimed, &mut self.claims),
            (&p.observed, &mut self.observations),
        ] {
            for &(id, base) in pairs {
                require(map.insert(id, base).is_none())?;
            }
            if map.len() > 131072 {
                return Err(8);
            }
        }
        if self.dirs.len() > 2_097_152 {
            return Err(8);
        }
        self.counts.aliases += p.counts.aliases;
        self.counts.skipped += p.counts.skipped;
        Ok(())
    }
    pub fn finish(mut self, records: u64, check: impl Fn() -> Result<()>) -> Result<Counts> {
        let root = self.root.ok_or(BAD)?;
        require(self.next == records && self.claims == self.observations)?;
        let mut path = Vec::new();
        // Mark a node on this path with zero, then compress to the root.
        for (i, mut id) in self
            .dirs
            .keys()
            .copied()
            .collect::<Vec<_>>()
            .into_iter()
            .enumerate()
        {
            if i.is_multiple_of(1024) {
                check()?;
            }
            while id != root && id != u64::MAX {
                let edge = self.dirs.get_mut(&id).ok_or(BAD)?;
                require(*edge != 0)?;
                if *edge == root {
                    break;
                }
                path.push(id);
                if path.len().is_multiple_of(1024) {
                    check()?;
                }
                id = std::mem::take(edge);
            }
            for n in path.drain(..) {
                self.dirs.insert(n, root);
            }
        }
        check()?;
        Ok(self.counts)
    }
}
