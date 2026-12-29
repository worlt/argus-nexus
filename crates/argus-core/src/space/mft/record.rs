use super::{BAD, Geometry, MASK, Result, require, runs};

pub(super) const LIST: u32 = 0x20;
pub(super) const NAME: u32 = 0x30;
pub(super) const DATA: u32 = 0x80;
pub(super) const BITMAP: u32 = 0xb0;

fn field<const N: usize>(b: &[u8], at: usize) -> Result<[u8; N]> {
    b.get(at..)
        .and_then(|s| s.first_chunk())
        .copied()
        .ok_or(BAD)
}

// Compare the metadata observed in the sequential window with the metadata
// obtained by chasing the attribute list. This is a drift check, not a
// substitute for a snapshot or a security boundary.
pub(super) fn revision(b: &[u8]) -> u64 {
    use std::hash::{DefaultHasher, Hasher};
    let mut hash = DefaultHasher::new();
    hash.write(b);
    hash.finish()
}
fn short(b: &[u8], at: usize) -> Result<usize> {
    Ok(u16::from_le_bytes(field(b, at)?) as usize)
}
fn word(b: &[u8], at: usize) -> Result<u32> {
    Ok(u32::from_le_bytes(field(b, at)?))
}
fn long(b: &[u8], at: usize) -> Result<u64> {
    Ok(u64::from_le_bytes(field(b, at)?))
}
fn text(b: &[u8], start: usize, chars: usize) -> Result<String> {
    let bytes = b.get(start..start + chars * 2).ok_or(BAD)?;
    let mut units = [0u16; 255];
    for (v, pair) in units.iter_mut().zip(bytes.as_chunks::<2>().0) {
        *v = u16::from_le_bytes(*pair);
    }
    let s = String::from_utf16(units.get(..chars).ok_or(BAD)?).map_err(|_| BAD)?;
    require(!s.contains('\0'))?;
    Ok(s)
}

pub(super) fn reference(id: u64, geo: Geometry) -> Result<()> {
    require(id >> 48 != 0 && (id & MASK) < geo.valid / geo.record)
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Key {
    pub kind: u32,
    pub name: String,
    pub first: u64,
    pub holder: u64,
    pub instance: usize,
}

#[derive(Debug)]
pub(super) struct Link {
    pub parent: u64,
    pub name: String,
    pub namespace: u8,
}

#[derive(Debug)]
pub(super) struct Extent {
    pub flags: usize,
    pub runs: Vec<runs::Run>,
    pub logical: u64,
    pub valid: u64,
    pub allocated: u64,
    pub physical: u64,
}

#[derive(Debug)]
pub(super) enum Value {
    Resident(usize),
    Metadata(Vec<u8>),
    Link(Link),
    Nonresident(Extent),
}

#[derive(Debug)]
pub(super) struct Attribute {
    pub key: Key,
    pub value: Value,
}

#[derive(Debug)]
pub(super) struct Record {
    pub id: u64,
    pub base: u64,
    pub dir: bool,
    pub links: usize,
    pub attrs: Vec<Attribute>,
}

fn named(b: &[u8], len: usize, off: usize, low: usize, high: usize) -> Result<String> {
    if len == 0 {
        return Ok(String::new());
    }
    require(off >= low && off.is_multiple_of(2) && off + 2 * len <= high)?;
    text(b, off, len)
}

pub(super) fn list(mut b: &[u8], geo: Geometry) -> Result<Vec<Key>> {
    let mut entries = Vec::new();
    while !b.is_empty() {
        let n = short(b, 4)?;
        require(n >= 26 && n.is_multiple_of(8) && entries.len() < 8192)?;
        let entry = b.split_off(..n).ok_or(BAD)?;
        let holder = long(entry, 16)?;
        reference(holder, geo)?;
        let kind = word(entry, 0)?;
        require(kind != LIST)?;
        entries.push(Key {
            kind,
            name: named(entry, entry[6] as usize, entry[7] as usize, 26, n)?,
            first: long(entry, 8)?,
            holder,
            instance: short(entry, 24)?,
        });
    }
    entries.sort_unstable();
    require(!entries.is_empty() && entries.windows(2).all(|p| p[0] != p[1]))?;
    Ok(entries)
}

fn link(b: &[u8], id: u64, geo: Geometry) -> Result<Link> {
    require(b.len() >= 66 && b[64] != 0 && b.len() == 66 + 2 * b[64] as usize && b[65] <= 3)?;
    let parent = long(b, 0)?;
    reference(parent, geo)?;
    let name = text(b, 66, b[64] as usize)?;
    let root = id & MASK == 5;
    require(if root {
        name == "." && parent == id
    } else {
        name != "."
            && name != ".."
            && !name.contains(['/', '\\', ':'])
            && parent & MASK != id & MASK
    })?;
    Ok(Link {
        parent,
        name,
        namespace: b[65],
    })
}

fn attribute(a: &[u8], holder: u64, geo: Geometry) -> Result<Attribute> {
    require(a.len() >= 24 && a[8] <= 1)?;
    let kind = word(a, 0)?;
    require((0x10..=0x100).contains(&kind) && kind % 16 == 0)?;
    let nonresident = a[8] != 0;
    let flags = short(a, 12)?;
    let extended = flags & 0x8001 != 0;
    require(flags & !0xc001 == 0 && !(extended && flags & 0x4000 != 0))?;
    let (min, offset) = if nonresident {
        (if extended { 72 } else { 64 }, short(a, 32)?)
    } else {
        (24, short(a, 20)?)
    };
    require(offset >= min && offset <= a.len() && offset.is_multiple_of(8))?;
    let name = named(a, a[9] as usize, short(a, 10)?, min, offset)?;
    if matches!(kind, 0x10 | LIST | NAME) {
        require(name.is_empty())?
    }
    let first = if nonresident { long(a, 16)? } else { 0 };
    let value = if nonresident {
        require(!matches!(kind, NAME | 0x10))?;
        let high = long(a, 24)?;
        let end = if high == u64::MAX { 0 } else { high + 1 };
        require((end == 0 && first == 0) || end > first)?;
        let runs = runs::decode(&a[offset..], first, end, geo.clusters)?;
        let allocated = long(a, 40)?;
        Value::Nonresident(Extent {
            flags,
            runs,
            allocated,
            logical: long(a, 48)?,
            valid: long(a, 56)?,
            physical: if extended { long(a, 64)? } else { allocated },
        })
    } else {
        let len = word(a, 16)? as usize;
        let b = a[offset..].get(..len).ok_or(BAD)?;
        match kind {
            NAME => Value::Link(link(b, holder, geo)?),
            LIST | BITMAP => Value::Metadata(b.to_vec()),
            0x10 => {
                require(b.len() >= 48)?;
                Value::Resident(len)
            }
            _ => Value::Resident(len),
        }
    };
    Ok(Attribute {
        key: Key {
            kind,
            name,
            first,
            holder,
            instance: short(a, 14)?,
        },
        value,
    })
}

// USA stride is fixed at 512, independent of sector size used for volume I/O.
pub(super) fn parse(b: &mut [u8], number: u64, geo: Geometry) -> Result<Option<Record>> {
    require(b.len() as u64 == geo.record && number < geo.valid / geo.record)?;
    if b.starts_with(&[0; 4]) && b.iter().all(|x| *x == 0) {
        return Ok(None);
    }
    require(b.starts_with(b"FILE"))?;
    let usa = short(b, 4)?;
    let count = short(b, 6)?;
    let first = short(b, 20)?;
    let used = word(b, 24)? as usize;
    require(
        count == 1 + b.len() / 512
            && usa >= 48
            && usa.is_multiple_of(2)
            && usa + count * 2 <= 510
            && first >= usa + count * 2
            && first.is_multiple_of(8)
            && used <= b.len()
            && used >= first + 8
            && used.is_multiple_of(8)
            && word(b, 28)? as usize == b.len()
            && word(b, 44)? as u64 == number,
    )?;
    let tag = field::<2>(b, usa)?;
    require(tag != [0, 0] && tag != [255, 255])?;
    for i in 1..count {
        let end = i * 512;
        require(b[end - 2..end] == tag)?;
        b.copy_within(usa + i * 2..usa + i * 2 + 2, end - 2);
    }
    let flags = short(b, 22)?;
    if flags & 1 == 0 {
        return Ok(None);
    }
    let id = number | ((short(b, 16)? as u64) << 48);
    reference(id, geo)?;
    let base = long(b, 32)?;
    if base != 0 {
        reference(base, geo)?;
        require(base & MASK != number)?;
    }
    let mut attrs: Vec<Attribute> = Vec::new();
    let mut rest = &b[first..used];
    loop {
        let kind = word(rest, 0)?;
        if kind == u32::MAX {
            require(rest.len() == 8)?;
            break;
        }
        let len = word(rest, 4)? as usize;
        require(len >= 24 && len.is_multiple_of(8))?;
        let a = attribute(rest.split_off(..len).ok_or(BAD)?, id, geo)?;
        require(attrs.iter().all(|x| x.key.instance != a.key.instance))?;
        attrs.push(a);
    }
    Ok(Some(Record {
        id,
        base,
        dir: flags & 2 != 0,
        links: short(b, 18)?,
        attrs,
    }))
}
