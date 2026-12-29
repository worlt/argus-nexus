//! Parse only name and size fields. No raw device data leaves this module.
mod pipeline;
mod reader;
use super::*;
pub use reader::{fast, fast_parallel};
use windows::Win32::System::Ioctl::*;
fn invalid_data(line: u32) -> u32 {
    #[cfg(test)]
    eprintln!("NTFS layout rejected at layout.rs:{line}");
    #[cfg(not(test))]
    let _ = line;
    13
}
fn traced_error(stage: &str, error: u32) -> u32 {
    #[cfg(test)]
    if error == 13 {
        eprintln!("NTFS fast scan returned error 13 from {stage}");
    }
    #[cfg(not(test))]
    let _ = stage;
    error
}
fn bytes<const N: usize>(b: &[u8], i: usize) -> Result<[u8; N]> {
    b.get(i..i + N)
        .ok_or_else(|| invalid_data(line!()))?
        .try_into()
        .map_err(|_| invalid_data(line!()))
}
fn word(b: &[u8], i: usize) -> Result<usize> {
    Ok(u32::from_le_bytes(bytes(b, i)?) as usize)
}
fn long(b: &[u8], i: usize) -> Result<u64> {
    Ok(u64::from_le_bytes(bytes(b, i)?))
}
fn tail(b: &[u8], offset: usize) -> Result<&[u8]> {
    b.get(offset..).ok_or_else(|| invalid_data(line!()))
}
fn root(id: u64) -> bool {
    id & 0x0000_ffff_ffff_ffff == 5
}
fn parse(b: &[u8], stats: &mut Counts) -> Result<Vec<Item>> {
    parse_checked(b, stats, |_| Ok(()))
}
fn parse_checked(
    b: &[u8],
    stats: &mut Counts,
    mut visit: impl FnMut(u64) -> Result<()>,
) -> Result<Vec<Item>> {
    let count = word(b, 0)?;
    if count > b.len() / 40 || (count != 0 && word(b, 4)? < 16) {
        return Err(invalid_data(line!()));
    }
    let mut out = Vec::with_capacity(count);
    // The input can be unaligned. Reuse storage for the largest NTFS name.
    let mut units = [0u16; 255];
    let mut file = tail(b, word(b, 4)?)?;
    for i in 0..count {
        let next = word(file, 4)?;
        if word(file, 0)? != 1 || (i + 1 < count && next < 40) {
            return Err(invalid_data(line!()));
        }
        let f = if next == 0 {
            file
        } else {
            file.get(..next).ok_or_else(|| invalid_data(line!()))?
        };
        file = tail(file, next)?;
        if f.len() < 40 {
            return Err(invalid_data(line!()));
        }
        let id = long(f, 16)?;
        visit(id)?;
        let attr = word(f, 12)? as u32;
        if root(id) {
            continue;
        }
        let dir = attr & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
        let mut at = word(f, 24)?;
        let mut name = None;
        while at != 0 {
            if at < 40 {
                return Err(invalid_data(line!()));
            }
            let n = tail(f, at)?;
            let step = word(n, 0)?;
            let flags = word(n, 4)? as u32;
            if flags & FILE_LAYOUT_NAME_ENTRY_DOS == 0
                || flags & FILE_LAYOUT_NAME_ENTRY_PRIMARY != 0
            {
                let len = word(n, 16)?;
                if !len.is_multiple_of(2)
                    || len > size_of_val(&units)
                    || (step != 0 && step < 24 + len)
                {
                    return Err(invalid_data(line!()));
                }
                let raw = n.get(24..24 + len).ok_or_else(|| invalid_data(line!()))?;
                let name_units = &mut units[..len / 2];
                for (unit, pair) in name_units.iter_mut().zip(raw.as_chunks::<2>().0) {
                    *unit = u16::from_le_bytes(*pair);
                }
                if let Ok(s) = String::from_utf16(name_units) {
                    if name.is_some() {
                        stats.aliases += 1
                    }
                    if name.is_none() || flags & FILE_LAYOUT_NAME_ENTRY_PRIMARY != 0 {
                        name = Some((long(n, 8)?, s));
                    }
                }
            }
            if step == 0 {
                break;
            }
            if step < 24 {
                return Err(invalid_data(line!()));
            }
            at = at.checked_add(step).ok_or_else(|| invalid_data(line!()))?;
        }
        let Some((parent, name)) = name else {
            stats.skipped += 1;
            continue;
        };
        let mut at = word(f, 28)?;
        let mut allocated = 0u64;
        let mut logical = 0u64;
        while at != 0 {
            if at < 40 {
                return Err(invalid_data(line!()));
            }
            let s = tail(f, at)?;
            let step = word(s, 4)?;
            let identifier = word(s, 44)?;
            let version = word(s, 0)?;
            let bad_version = !matches!(version, 1 | 2);
            let bad_identifier_alignment = !identifier.is_multiple_of(2);
            let bad_identifier_bounds = identifier > s.len() - 48;
            let bad_step = step != 0 && step < 48 + identifier;
            if bad_version || bad_identifier_alignment || bad_identifier_bounds || bad_step {
                #[cfg(test)]
                eprintln!(
                    "NTFS stream layout rejected: version={}, step={}, identifier={}, buffer_len={}, bad_version={}, bad_identifier_alignment={}, bad_identifier_bounds={}, bad_step={}",
                    version,
                    step,
                    identifier,
                    s.len(),
                    bad_version,
                    bad_identifier_alignment,
                    bad_identifier_bounds,
                    bad_step,
                );
                return Err(invalid_data(line!()));
            }
            if word(s, 36)? == 0x80 {
                let size = long(s, 16)?;
                let eof = long(s, 24)?;
                if size > i64::MAX as u64 || eof > i64::MAX as u64 {
                    return Err(invalid_data(line!()));
                }
                // Match FILE_ID_BOTH_DIR_INFO::AllocationSize, including resident streams.
                allocated = allocated.saturating_add(size);
                logical = logical.saturating_add(eof);
            }
            if step == 0 {
                break;
            }
            if step < 48 {
                return Err(invalid_data(line!()));
            }
            at = at.checked_add(step).ok_or_else(|| invalid_data(line!()))?;
        }
        out.push(Item {
            id,
            parent: if root(parent) { 0 } else { parent },
            name,
            dir,
            allocated,
            logical,
        });
    }
    Ok(out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layout_names_use_only_the_current_length_and_reject_bad_utf16() {
        let mut data = vec![0u8; 16];
        data[0] = 3;
        data[4] = 16;
        let long: Vec<u16> = "文"
            .repeat(253)
            .encode_utf16()
            .chain("📚".encode_utf16())
            .collect();
        for (id, name) in [(7, &long[..]), (8, &[0xd800][..]), (9, &[65][..])] {
            let size = 64 + name.len() * 2;
            let start = data.len();
            data.resize(start + size, 0);
            let f = &mut data[start..];
            f[0] = 1;
            f[4..8].copy_from_slice(&(size as u32).to_le_bytes());
            f[16] = id;
            f[24] = 40;
            f[48] = 5;
            f[56..60].copy_from_slice(&(size_of_val(name) as u32).to_le_bytes());
            for (dst, unit) in f[64..].as_chunks_mut::<2>().0.iter_mut().zip(name) {
                *dst = unit.to_le_bytes();
            }
        }
        let mut counts = Counts::default();
        let rows = parse(&data, &mut counts).unwrap();
        assert_eq!(counts.skipped, 1);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].name, String::from_utf16(&long).unwrap());
        assert_eq!(rows[1].name, "A");
        data[72..76].copy_from_slice(&512u32.to_le_bytes());
        assert!(matches!(parse(&data, &mut counts), Err(13)));
    }

    #[test]
    fn layout_and_truncation() {
        let mut b = vec![0u8; 136];
        for (offset, value) in [
            (0, 1u32),
            (4, 16),
            (16, 1),
            (32, 99),
            (40, 40),
            (44, 72),
            (64, 5),
            (72, 2),
            (80, 65),
            (88, 2),
            (104, 4096),
            (112, 9999),
            (124, 128),
        ] {
            b[offset..offset + 4].copy_from_slice(&value.to_le_bytes())
        }
        let mut c = Counts::default();
        let a = parse(&b, &mut c).unwrap();
        assert_eq!((a[0].parent, a[0].allocated, a[0].logical), (0, 4096, 9999));
        b[88] = 1;
        assert_eq!((parse(&b, &mut c).unwrap()[0].allocated), 4096);
        b[88] = 2;
        for i in 0..136 {
            assert!(parse(&b[..i], &mut c).is_err())
        }
        b[96] = STREAM_LAYOUT_ENTRY_RESIDENT as u8;
        b[104..112].copy_from_slice(&64u64.to_le_bytes());
        assert_eq!(parse(&b, &mut c).unwrap()[0].allocated, 64);
        b[96] = STREAM_LAYOUT_ENTRY_NO_CLUSTERS_ALLOCATED as u8;
        b[104..112].copy_from_slice(&0u64.to_le_bytes());
        let sparse = parse(&b, &mut c).unwrap();
        assert_eq!((sparse[0].allocated, sparse[0].logical), (0, 9999));
        b[96] = 0;
        b[132] = 2;
        assert!(parse(&b, &mut c).is_err());
        b[132] = 0;
        b[56] = 1;
        assert!(parse(&b, &mut c).is_err());
        b[56] = 0;
        b[88] = 3;
        assert!(parse(&b, &mut c).is_err());
    }
}
