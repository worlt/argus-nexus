//! Bounded NTFS file layout queries. Never read volume sectors or file data.
use super::{
    pipeline::{self, Page},
    *,
};
use crate::util::OwnedHandle;
use std::{
    fs::{File, OpenOptions},
    ops::Range,
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
    sync::atomic::Ordering,
    thread,
};
use windows::Win32::{
    Foundation::{ERROR_IO_PENDING, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT},
    System::IO::{CancelIoEx, DeviceIoControl, GetOverlappedResult, OVERLAPPED},
};

const WINDOW: u64 = 8192;
const MAX_READERS: usize = 4;
const RECORD_MASK: u64 = (1 << 48) - 1;

// The high 16 bits of an NTFS file reference are a reuse sequence. Use
// record numbers for partitioning only. The index needs the entire ID.
fn input(range: Option<&Range<u64>>) -> QUERY_FILE_LAYOUT_INPUT {
    let mut query = QUERY_FILE_LAYOUT_INPUT {
        Flags: QUERY_FILE_LAYOUT_RESTART
            | QUERY_FILE_LAYOUT_INCLUDE_NAMES
            | QUERY_FILE_LAYOUT_INCLUDE_STREAMS
            | QUERY_FILE_LAYOUT_INCLUDE_STREAMS_WITH_NO_CLUSTERS_ALLOCATED,
        ..Default::default()
    };
    if let Some(r) = range {
        query.FilterType = QUERY_FILE_LAYOUT_FILTER_TYPE_FILEID;
        query.Anonymous.FilterEntryCount = 1;
        query.Filter.FileReferenceRanges = [FILE_REFERENCE_RANGE {
            StartingFileReferenceNumber: r.start,
            EndingFileReferenceNumber: r.end - 1,
        }];
    }
    query
}

struct Cursor {
    file: File,
    event: OwnedHandle,
    buffer: Vec<u8>,
}

impl Cursor {
    fn open(letter: char, expected: &Volume) -> Result<Self> {
        let volume = Drive::read(letter)
            .map_err(|error| traced_error("Drive::read", error))?
            .ntfs
            .ok_or(50u32)?;
        if &volume != expected {
            return Err(1167);
        }
        // Independent file objects are essential: RESTART replaces the
        // filter and cursor on this file object. Never clone a handle.
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(FILE_FLAG_OVERLAPPED.0)
            .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE).0)
            .open(volume.guid.trim_end_matches('\\'))
            .map_err(|e| traced_error("open volume GUID", e.raw_os_error().unwrap_or(31) as u32))?;
        let mut serial = 0;
        unsafe {
            GetVolumeInformationByHandleW(
                HANDLE(file.as_raw_handle()),
                None,
                Some(&mut serial),
                None,
                None,
                None,
            )
        }
        .map_err(|error| traced_error("GetVolumeInformationByHandleW", code(error)))?;
        if serial != volume.serial {
            return Err(1167);
        }
        let event = OwnedHandle(unsafe { CreateEventW(None, true, false, None) }.map_err(code)?);
        Ok(Self {
            file,
            event,
            buffer: vec![0; 512 * 1024],
        })
    }
}

// The connection callback is supplied by the caller. Drain even if it
// unwinds while Windows still owns the stack OVERLAPPED and the two buffers.
struct Pending<'a> {
    handle: HANDLE,
    ov: &'a OVERLAPPED,
    finished: bool,
}

impl Drop for Pending<'_> {
    fn drop(&mut self) {
        if !self.finished {
            let mut used = 0;
            unsafe {
                let _ = CancelIoEx(self.handle, Some(self.ov));
                let _ = GetOverlappedResult(self.handle, self.ov, &mut used, true);
            }
        }
    }
}

impl Source for Cursor {
    fn request(
        &mut self,
        query: Option<&QUERY_FILE_LAYOUT_INPUT>,
        connected: &mut impl FnMut() -> bool,
    ) -> Result<&[u8]> {
        if !connected() {
            return Err(995);
        }
        let handle = HANDLE(self.file.as_raw_handle());
        unsafe { ResetEvent(self.event.0) }.map_err(code)?;
        let mut ov = OVERLAPPED {
            hEvent: self.event.0,
            ..Default::default()
        };
        let (control, ptr, len) = match query {
            Some(q) => (
                FSCTL_QUERY_FILE_LAYOUT,
                Some(std::ptr::from_ref(q).cast()),
                size_of_val(q) as u32,
            ),
            None => (FSCTL_GET_NTFS_VOLUME_DATA, None, 0),
        };
        let mut used = 0;
        let mut result = unsafe {
            DeviceIoControl(
                handle,
                control,
                ptr,
                len,
                Some(self.buffer.as_mut_ptr().cast()),
                self.buffer.len() as u32,
                Some(&mut used),
                Some(&mut ov),
            )
        }
        .map_err(code);
        if result == Err(ERROR_IO_PENDING.0) {
            let mut pending = Pending {
                handle,
                ov: &ov,
                finished: false,
            };
            let started = std::time::Instant::now();
            loop {
                let wait = unsafe { WaitForSingleObject(self.event.0, 250) };
                if wait == WAIT_OBJECT_0 {
                    result =
                        unsafe { GetOverlappedResult(handle, &ov, &mut used, true) }.map_err(code);
                    pending.finished = true;
                    break;
                }
                let timeout = started.elapsed().as_secs() >= 25;
                if wait != WAIT_TIMEOUT || timeout || !connected() {
                    return Err(if timeout { 1460 } else { 995 });
                }
            }
        }
        match result {
            Err(18 | 38) if query.is_some() => return Ok(&[]),
            Err(234) if query.is_some() && used >= 16 => (),
            other => other.map_err(|e| traced_error("DeviceIoControl", e))?,
        }
        self.buffer
            .get(..used as usize)
            .ok_or_else(|| invalid_data(line!()))
    }
}

trait Source {
    fn request(
        &mut self,
        query: Option<&QUERY_FILE_LAYOUT_INPUT>,
        connected: &mut impl FnMut() -> bool,
    ) -> Result<&[u8]>;

    // Validate the driver's range semantics against an interior slice of
    // an unfiltered response before publishing anything. Some systems accept
    // the filter but ignore its boundaries or interpret full IDs differently.
    fn plan(&mut self, connected: &mut impl FnMut() -> bool) -> Result<Option<u64>> {
        let data = self.request(None, connected)?;
        let len = long(
            data,
            std::mem::offset_of!(NTFS_VOLUME_DATA_BUFFER, MftValidDataLength),
        )?;
        let size = word(
            data,
            std::mem::offset_of!(NTFS_VOLUME_DATA_BUFFER, BytesPerFileRecordSegment),
        )? as u64;
        if !size.is_power_of_two()
            || size < 512
            || !len.is_multiple_of(size)
            || len / size > RECORD_MASK
        {
            return Err(13);
        }
        let end = len / size;
        if end < WINDOW * 2 {
            return Ok(None);
        }
        let data = self.request(Some(&input(None)), connected)?;
        let ids = references(data)?;
        if ids.len() < 64
            || ids
                .windows(2)
                .any(|p| p[0] & RECORD_MASK >= p[1] & RECORD_MASK)
        {
            return Ok(None);
        }
        let sample = &ids[ids.len() / 4..ids.len() / 2];
        let range = (sample[0] & RECORD_MASK)..((sample[sample.len() - 1] & RECORD_MASK) + 1);
        if range.end > end || !sample.iter().any(|id| *id > RECORD_MASK) {
            return Ok(None);
        }
        let filtered = self.request(Some(&input(Some(&range))), connected)?;
        Ok((references(filtered)? == sample).then_some(end))
    }
}

fn references(data: &[u8]) -> Result<Vec<u64>> {
    let mut ids = Vec::new();
    if !data.is_empty() {
        parse_checked(data, &mut Counts::default(), |id| {
            ids.push(id);
            Ok(())
        })?;
    }
    Ok(ids)
}

struct Scan<S> {
    cursor: S,
    next: u64,
    stride: u64,
    end: Option<u64>,
    previous: Option<u64>,
    #[cfg(test)]
    query_time: std::time::Duration,
    #[cfg(test)]
    parse_time: std::time::Duration,
}

impl<S: Source> Scan<S> {
    fn new(cursor: S, lane: usize, width: usize, end: Option<u64>) -> Self {
        Self {
            cursor,
            next: lane as u64 * WINDOW,
            stride: width as u64 * WINDOW,
            end,
            previous: None,
            #[cfg(test)]
            query_time: Default::default(),
            #[cfg(test)]
            parse_time: Default::default(),
        }
    }

    fn read(&mut self, mut connected: impl FnMut() -> bool) -> Result<Option<Page>> {
        let range = self.end.map(|end| self.next..(self.next + WINDOW).min(end));
        if range.as_ref().is_some_and(Range::is_empty) {
            return Ok(None);
        }
        let mut query = input(range.as_ref());
        if range.is_none() && self.previous.is_some() {
            query.Flags &= !QUERY_FILE_LAYOUT_RESTART;
        }
        let mut page = Page::default();
        loop {
            #[cfg(test)]
            let start = std::time::Instant::now();
            let data = self.cursor.request(Some(&query), &mut connected)?;
            #[cfg(test)]
            {
                self.query_time += start.elapsed();
            }
            if data.is_empty() || word(data, 0)? == 0 {
                if range.is_some() {
                    self.next += self.stride;
                    return Ok(Some(page));
                }
                return if self.previous.is_none() {
                    Err(50)
                } else {
                    Ok(None)
                };
            }
            #[cfg(test)]
            let start = std::time::Instant::now();
            if let Some(bounds) = &range {
                page.items
                    .extend(parse_checked(data, &mut page.counts, |id| {
                        let record = id & RECORD_MASK;
                        if !bounds.contains(&record) || self.previous.is_some_and(|n| n >= record) {
                            return Err(invalid_data(line!()));
                        }
                        self.previous = Some(record);
                        Ok(())
                    })?);
            } else {
                let first = long(tail(data, word(data, 4)?)?, 16)?;
                if self.previous == Some(first) {
                    return Err(invalid_data(line!()));
                }
                self.previous = Some(first);
                page.items = parse(data, &mut page.counts)?;
            }
            #[cfg(test)]
            {
                self.parse_time += start.elapsed();
            }
            if range.is_none() {
                return Ok(Some(page));
            }
            query.Flags &= !QUERY_FILE_LAYOUT_RESTART;
        }
    }
}

#[cfg(test)]
impl<S> Drop for Scan<S> {
    fn drop(&mut self) {
        eprintln!(
            "NTFS ranged={} query={:?} parse={:?}",
            self.end.is_some(),
            self.query_time,
            self.parse_time
        );
    }
}

/// Single-cursor path for memory-limited scans and legacy clients.
pub fn fast(
    letter: char,
    expected: &Volume,
    mut connected: impl FnMut() -> bool,
    mut batch: impl FnMut(Vec<Item>) -> Result<()>,
) -> Result<Counts> {
    let mut scan = Scan::new(Cursor::open(letter, expected)?, 0, 1, None);
    let mut total = Counts::default();
    while let Some(page) = scan.read(&mut connected)? {
        total.aliases += page.counts.aliases;
        total.skipped += page.counts.skipped;
        batch(page.items)?;
    }
    Ok(total)
}

/// Complete scans overlap independent queries with ordered delivery. If the
/// driver lacks ranges, one reader can still work ahead of the pipe.
pub fn fast_parallel(
    letter: char,
    expected: &Volume,
    connected: impl FnMut() -> bool,
    batch: impl FnMut(Vec<Item>) -> Result<()>,
) -> Result<(Counts, usize)> {
    let first = Cursor::open(letter, expected)?;
    let max = thread::available_parallelism()
        .map_or(1, usize::from)
        .min(MAX_READERS);
    run(
        first,
        || Cursor::open(letter, expected),
        max,
        connected,
        batch,
    )
}

fn run<S: Source + Send>(
    mut first: S,
    open: impl Fn() -> Result<S>,
    max: usize,
    mut connected: impl FnMut() -> bool,
    batch: impl FnMut(Vec<Item>) -> Result<()>,
) -> Result<(Counts, usize)> {
    let end = if max > 1 {
        match first.plan(&mut connected) {
            Err(1 | 50 | 87) => None,
            other => other?,
        }
    } else {
        None
    };
    let width = end.map_or(1, |n| max.min(n.div_ceil(WINDOW) as usize));
    log::info!(target: "argus_diagnostics", "NTFS file layout readers={width}");
    #[cfg(test)]
    eprintln!("NTFS file layout readers={width}");
    let mut lanes = vec![Scan::new(first, 0, width, end)];
    for lane in 1..width {
        if !connected() {
            return Err(995);
        }
        lanes.push(Scan::new(open()?, lane, width, end));
    }
    let counts = pipeline::run(
        lanes,
        |scan, failure| scan.read(|| failure.load(Ordering::Relaxed) == 0),
        connected,
        batch,
    )?;
    Ok((counts, width))
}

#[cfg(test)]
mod tests;
