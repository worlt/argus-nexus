use super::{
    BAD, Geometry, Result,
    device::{Device, Reader},
    record::{Attribute, BITMAP, DATA, LIST, Link, NAME, Record, Value},
    require,
    runs::{self, Run},
};

#[derive(Default, Debug, PartialEq, Eq)]
pub(super) struct Stream {
    pub runs: Vec<Run>,
    pub logical: u64,
    pub allocated: u64,
    pub valid: u64,
}

// Only metadata streams are ever followed. For ordinary DATA streams
// validate the mapping and account for sizes without reading their contents.
pub(super) fn stream(group: &[Attribute], geo: Geometry, badclus: bool) -> Result<Stream> {
    let mut out = Stream::default();
    let first = group.first().ok_or(BAD)?;
    let Value::Nonresident(head) = &first.value else {
        require(group.len() == 1)?;
        if let Value::Resident(n) = first.value {
            out.logical = n as u64;
            out.valid = out.logical;
            out.allocated = out.logical.next_multiple_of(8);
        }
        return Ok(out);
    };
    require(
        first.key.first == 0
            && head.valid <= head.logical
            && head.logical <= head.allocated
            && head.allocated <= i64::MAX as u64
            && head.allocated.is_multiple_of(geo.cluster),
    )?;
    let mut next = 0u64;
    for a in group {
        let Value::Nonresident(ext) = &a.value else {
            return Err(BAD);
        };
        require(
            ext.flags == head.flags
                && a.key.first == next
                && (!ext.runs.is_empty() || group.len() == 1),
        )?;
        for run in &ext.runs {
            next = next.checked_add(run.len).ok_or(BAD)?;
            out.runs.push(*run);
        }
    }
    require(next == head.allocated / geo.cluster)?;
    let sparse = head.flags & 0x8001 != 0;
    let physical = runs::validate(&out.runs, geo, sparse || badclus)?;
    require(physical == head.physical || (badclus && !sparse))?;
    out.logical = head.logical;
    out.valid = head.valid;
    out.allocated = physical;
    Ok(out)
}

pub(super) fn metadata<D: Device>(
    reader: &mut Reader<D>,
    group: &[Attribute],
    limit: usize,
) -> Result<Vec<u8>> {
    let first = group.first().ok_or(BAD)?;
    require(matches!(first.key.kind, LIST | BITMAP) && first.key.name.is_empty())?;
    match &first.value {
        Value::Metadata(bytes) if group.len() == 1 && bytes.len() <= limit => Ok(bytes.clone()),
        Value::Nonresident(head) if head.flags == 0 => {
            let map = stream(group, reader.geo, false)?;
            require(map.valid == map.logical && map.valid <= limit as u64)?;
            let mut bytes = vec![0; map.valid as usize];
            reader.mapped(&map.runs, 0, &mut bytes)?;
            Ok(bytes)
        }
        _ => Err(BAD),
    }
}

#[derive(Default)]
pub(super) struct Contents {
    pub allocated: u64,
    pub logical: u64,
    pub names: Vec<Link>,
    pub data: Option<Stream>,
    pub bitmap: Vec<u8>,
}

impl Record {
    pub fn contents<D: Device>(self, reader: &mut Reader<D>) -> Result<Contents> {
        let geo = reader.geo;
        let number = self.id & super::MASK;
        let mut attrs = self.attrs;
        attrs.sort_unstable_by(|a, b| a.key.cmp(&b.key));
        let mut result = Contents::default();
        let mut standard = false;
        // Reject overlaps across named streams and metadata, not only
        // between the extents of the same attribute.
        let mut spans = Vec::new();
        for a in &attrs {
            if let Value::Nonresident(ext) = &a.value {
                for run in &ext.runs {
                    if let Some(start) = run.lcn {
                        spans.push((start, start + run.len));
                    }
                }
            }
        }
        spans.sort_unstable();
        require(spans.windows(2).all(|p| p[0].1 <= p[1].0))?;
        for group in attrs.chunk_by_mut(|a, b| a.key.kind == b.key.kind && a.key.name == b.key.name)
        {
            let key = &group[0].key;
            if key.kind == NAME {
                for attr in group {
                    let Value::Link(link) = std::mem::replace(&mut attr.value, Value::Resident(0))
                    else {
                        return Err(BAD);
                    };
                    result.names.push(link);
                }
                continue;
            }
            // The attribute list was consumed by Reader::resolve.
            if key.kind == LIST {
                continue;
            }
            let badclus = number == 8 && key.kind == DATA && key.name == "$Bad";
            let map = stream(group, geo, badclus)?;
            match key.kind {
                0x10 => standard = true,
                DATA => {
                    result.logical = result.logical.checked_add(map.logical).ok_or(BAD)?;
                    result.allocated = result.allocated.checked_add(map.allocated).ok_or(BAD)?;
                    if number == 0 && key.name.is_empty() {
                        require(matches!(&group[0].value, Value::Nonresident(h) if h.flags == 0))?;
                        result.data = Some(map);
                    }
                }
                BITMAP if number == 0 && key.name.is_empty() => {
                    result.bitmap = metadata(reader, group, 16 << 20)?;
                }
                _ => {}
            }
        }
        require(standard || (12..16).contains(&number))?;
        Ok(result)
    }
}
