//! Parse only name and size fields. No raw device data leaves this module.
use super::*;
use std::{
    fs::OpenOptions,
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
};
use windows::Win32::{
    Foundation::{ERROR_IO_PENDING, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT},
    System::{
        IO::{CancelIoEx, DeviceIoControl, GetOverlappedResult, OVERLAPPED},
        Ioctl::*,
    },
};
fn bytes<const N: usize>(b: &[u8], i: usize) -> Result<[u8; N]> {
    b.get(i..i + N).ok_or(13u32)?.try_into().map_err(|_| 13)
}
fn word(b: &[u8], i: usize) -> Result<usize> {
    Ok(u32::from_le_bytes(bytes(b, i)?) as usize)
}
fn long(b: &[u8], i: usize) -> Result<u64> {
    Ok(u64::from_le_bytes(bytes(b, i)?))
}
fn tail(b: &[u8], offset: usize) -> Result<&[u8]> {
    b.get(offset..).ok_or(13)
}
fn root(id: u64) -> bool {
    id & 0x0000_ffff_ffff_ffff == 5
}
fn parse(b: &[u8], stats: &mut Counts) -> Result<Vec<Item>> {
    let count = word(b, 0)?;
    if count > b.len() / 40 || (count != 0 && word(b, 4)? < 16) {
        return Err(13);
    }
    let mut out = Vec::with_capacity(count);
    let mut file = tail(b, word(b, 4)?)?;
    for i in 0..count {
        let next = word(file, 4)?;
        if word(file, 0)? != 1 || (i + 1 < count && next < 40) {
            return Err(13);
        }
        let f = if next == 0 {
            file
        } else {
            file.get(..next).ok_or(13u32)?
        };
        file = tail(file, next)?;
        if f.len() < 40 {
            return Err(13);
        }
        let id = long(f, 16)?;
        let attr = word(f, 12)? as u32;
        if root(id) {
            continue;
        }
        let dir = attr & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
        let mut at = word(f, 24)?;
        let mut name = None;
        while at != 0 {
            if at < 40 {
                return Err(13);
            }
            let n = tail(f, at)?;
            let step = word(n, 0)?;
            let flags = word(n, 4)? as u32;
            if flags & FILE_LAYOUT_NAME_ENTRY_DOS == 0
                || flags & FILE_LAYOUT_NAME_ENTRY_PRIMARY != 0
            {
                let len = word(n, 16)?;
                if !len.is_multiple_of(2) || len > 510 || (step != 0 && step < 24 + len) {
                    return Err(13);
                }
                let raw = n.get(24..24 + len).ok_or(13u32)?;
                let units: Vec<_> = raw
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|s| u16::from_le_bytes(*s))
                    .collect();
                if let Ok(s) = String::from_utf16(&units) {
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
                return Err(13);
            }
            at = at.checked_add(step).ok_or(13u32)?;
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
                return Err(13);
            }
            let s = tail(f, at)?;
            let step = word(s, 4)?;
            let identifier = word(s, 44)?;
            if word(s, 0)? != 2
                || !identifier.is_multiple_of(2)
                || identifier > s.len() - 48
                || (step != 0 && step < 48 + identifier)
            {
                return Err(13);
            }
            if word(s, 36)? == 0x80 {
                let size = long(s, 16)?;
                let eof = long(s, 24)?;
                if size > i64::MAX as u64 || eof > i64::MAX as u64 {
                    return Err(13);
                }
                if word(s, 8)? as u32
                    & (STREAM_LAYOUT_ENTRY_RESIDENT | STREAM_LAYOUT_ENTRY_NO_CLUSTERS_ALLOCATED)
                    == 0
                {
                    allocated = allocated.saturating_add(size)
                }
                logical = logical.saturating_add(eof);
            }
            if step == 0 {
                break;
            }
            if step < 48 {
                return Err(13);
            }
            at = at.checked_add(step).ok_or(13u32)?;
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
/// Resolve the drive locally, then open only the OS-returned volume GUID. Check
/// the mounted volume again on the actual handle before querying any names.
pub fn fast(
    letter: char,
    expected: &Volume,
    mut connected: impl FnMut() -> bool,
    mut batch: impl FnMut(Vec<Item>) -> Result<()>,
) -> Result<Counts> {
    let volume = Drive::read(letter)?.ntfs.ok_or(50u32)?;
    if &volume != expected {
        return Err(1167);
    }
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OVERLAPPED.0)
        .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE).0)
        .open(volume.guid.trim_end_matches('\\'))
        .map_err(|e| e.raw_os_error().unwrap_or(31) as u32)?;
    let handle = HANDLE(file.as_raw_handle());
    let mut serial = 0;
    unsafe { GetVolumeInformationByHandleW(handle, None, Some(&mut serial), None, None, None) }
        .map_err(code)?;
    if serial != volume.serial {
        return Err(1167);
    }
    let mut input = QUERY_FILE_LAYOUT_INPUT {
        Flags: QUERY_FILE_LAYOUT_RESTART
            | QUERY_FILE_LAYOUT_INCLUDE_NAMES
            | QUERY_FILE_LAYOUT_INCLUDE_STREAMS
            | QUERY_FILE_LAYOUT_INCLUDE_STREAMS_WITH_NO_CLUSTERS_ALLOCATED,
        ..Default::default()
    };
    let mut buf = vec![0u8; 512 * 1024];
    let mut stats = Counts::default();
    let mut previous = None;
    let event =
        crate::util::OwnedHandle(unsafe { CreateEventW(None, false, false, None) }.map_err(code)?);
    loop {
        if !connected() {
            return Err(995);
        }
        let mut ov = OVERLAPPED {
            hEvent: event.0,
            ..Default::default()
        };
        let mut used = 0;
        let mut r = unsafe {
            DeviceIoControl(
                handle,
                FSCTL_QUERY_FILE_LAYOUT,
                Some((&raw const input).cast()),
                size_of_val(&input) as u32,
                Some(buf.as_mut_ptr().cast()),
                buf.len() as u32,
                Some(&mut used),
                Some(&mut ov),
            )
        }
        .map_err(code);
        if r == Err(ERROR_IO_PENDING.0) {
            let started = std::time::Instant::now();
            loop {
                let wait = unsafe { WaitForSingleObject(event.0, 250) };
                if wait == WAIT_OBJECT_0 {
                    r = unsafe { GetOverlappedResult(handle, &ov, &mut used, false) }.map_err(code);
                    break;
                }
                let timeout = started.elapsed().as_secs() >= 25;
                if wait != WAIT_TIMEOUT || timeout || !connected() {
                    // Drain before releasing the borrowed buffers and OVERLAPPED.
                    unsafe {
                        let _ = CancelIoEx(handle, Some(&ov));
                        let _ = GetOverlappedResult(handle, &ov, &mut used, true);
                    }
                    return Err(if timeout { 1460 } else { 995 });
                }
            }
        }
        match r {
            Err(18 | 38) => break,
            Err(234) if used >= 16 => (),
            other => other?,
        }
        if used == 0 {
            break;
        }
        let data = buf.get(..used as usize).ok_or(13u32)?;
        if word(data, 0)? == 0 {
            break;
        }
        let first = long(tail(data, word(data, 4)?)?, 16)?;
        if previous == Some(first) {
            return Err(13);
        }
        previous = Some(first);
        batch(parse(data, &mut stats)?)?;
        input.Flags &= !QUERY_FILE_LAYOUT_RESTART;
    }
    if previous.is_none() {
        return Err(50);
    }
    Ok(stats)
}
#[cfg(test)]
mod tests {
    use super::*;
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
        for i in 0..136 {
            assert!(parse(&b[..i], &mut c).is_err())
        }
        b[96] = STREAM_LAYOUT_ENTRY_RESIDENT as u8;
        assert_eq!(parse(&b, &mut c).unwrap()[0].allocated, 0);
        b[96] = STREAM_LAYOUT_ENTRY_NO_CLUSTERS_ALLOCATED as u8;
        let sparse = parse(&b, &mut c).unwrap();
        assert_eq!((sparse[0].allocated, sparse[0].logical), (0, 9999));
        b[96] = 0;
        b[132] = 2;
        assert!(parse(&b, &mut c).is_err());
        b[132] = 0;
        b[56] = 1;
        assert!(parse(&b, &mut c).is_err());
    }
}
