use super::{
    BAD, MASK, Result,
    device::{Device, Reader},
    record::{self, DATA, LIST, Record, Value},
    require,
    runs::{self, Run},
    stream,
};

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Table {
    pub runs: Vec<Run>,
    pub bitmap: Vec<u8>,
    pub id: u64,
}
impl Table {
    pub fn used(&self, n: u64) -> Result<bool> {
        Ok(self.bitmap.get((n / 8) as usize).ok_or(BAD)? & (1 << (n % 8)) != 0)
    }
}

impl<D: Device> Reader<'_, D> {
    // While bootstrapping record zero only use the already proven prefix.
    // No speculative read from the apparent contiguous end of the file.
    fn prefix(&self, base: &Record) -> Result<Vec<Run>> {
        let mut map = Vec::new();
        for a in &base.attrs {
            if a.key.kind == DATA && a.key.name.is_empty() {
                let Value::Nonresident(ext) = &a.value else {
                    return Err(BAD);
                };
                require(ext.flags == 0 && !ext.runs.is_empty())?;
                map.extend_from_slice(&ext.runs);
            }
        }
        map.sort_unstable_by_key(|r| r.vcn);
        require(map.first().and_then(|r| r.lcn) == Some(self.geo.start))?;
        let mut next = 0;
        for (i, r) in map.iter().enumerate() {
            require(r.vcn >= next)?;
            if r.vcn > next {
                map.truncate(i);
                break;
            }
            next = r.vcn.checked_add(r.len).ok_or(BAD)?;
        }
        runs::validate(&map, self.geo, false)?;
        Ok(map)
    }

    pub fn resolve(&mut self, base: &mut Record, table: Option<&Table>) -> Result<Vec<(u64, u64)>> {
        let mut lists = base.attrs.iter().filter(|a| a.key.kind == LIST);
        let Some(list) = lists.next() else {
            return Ok(Vec::new());
        };
        require(lists.next().is_none())?;
        let bytes = stream::metadata(self, std::slice::from_ref(list), 256 << 10)?;
        let entries = record::list(&bytes, self.geo)?;
        let mut holders: Vec<_> = entries
            .iter()
            .map(|k| k.holder)
            .filter(|h| *h != base.id)
            .collect();
        holders.sort_unstable();
        holders.dedup();
        holders.sort_unstable_by_key(|id| id & MASK);
        require(holders.len() <= 256 && holders.len() as u64 * self.geo.record <= 1 << 20)?;
        let mut raw = vec![0; self.geo.record as usize];
        let mut revisions = Vec::with_capacity(holders.len());
        for id in holders {
            let number = id & MASK;
            require(number != base.id & MASK)?;
            let prefix;
            let runs = match table {
                Some(t) => {
                    require(t.used(number)?)?;
                    &t.runs
                }
                None => {
                    prefix = self.prefix(base)?;
                    &prefix
                }
            };
            self.mapped(runs, number * self.geo.record, &mut raw)?;
            let ext = record::parse(&mut raw, number, self.geo)?.ok_or(BAD)?;
            require(
                ext.id == id
                    && ext.base == base.id
                    && !ext.attrs.is_empty()
                    && ext.attrs.iter().all(|a| a.key.kind != LIST),
            )?;
            revisions.push((id, record::revision(&raw)));
            base.attrs.extend(ext.attrs);
        }
        let mut actual: Vec<_> = base
            .attrs
            .iter()
            .filter(|a| a.key.kind != LIST)
            .map(|a| &a.key)
            .collect();
        actual.sort_unstable();
        require(actual.into_iter().eq(&entries))?;
        Ok(revisions)
    }

    pub fn table(&mut self) -> Result<Table> {
        let geo = self.geo;
        let mut b = vec![0; geo.record as usize];
        self.exact(geo.start * geo.cluster, &mut b)?;
        let mut base = record::parse(&mut b, 0, geo)?.ok_or(BAD)?;
        let id = base.id;
        require(base.base == 0 && !base.dir)?;
        let holders = self.resolve(&mut base, None)?;
        let contents = base.contents(self)?;
        let data = contents.data.ok_or(BAD)?;
        require(
            data.valid == geo.valid
                && data.runs.first().and_then(|r| r.lcn) == Some(geo.start)
                && contents
                    .names
                    .iter()
                    .any(|n| n.name == "$MFT" && n.parent & MASK == 5)
                && contents.bitmap.len() as u64 >= (geo.valid / geo.record).div_ceil(8),
        )?;
        let table = Table {
            runs: data.runs,
            bitmap: contents.bitmap,
            id,
        };
        require(table.used(0)? && table.used(5)?)?;
        for (holder, _) in holders {
            require(table.used(holder & MASK)?)?;
        }
        Ok(table)
    }
}
