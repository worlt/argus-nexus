//! Pull new events from the local System log. All handles stay on the subscribing thread.
#![cfg(windows)]

#[cfg(feature = "vhdx-lab")]
#[path = "system_events/lab.rs"]
pub mod lab;

use std::{
    io,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr::null,
    time::{Duration, Instant},
};

use windows_sys::{
    Win32::{
        Foundation::{ERROR_NO_MORE_ITEMS, WAIT_OBJECT_0, WAIT_TIMEOUT},
        System::{
            EventLog::{
                EVT_HANDLE, EVT_VARIANT, EVT_VARIANT_TYPE_ARRAY, EvtClose, EvtGetLogInfo,
                EvtGetQueryInfo, EvtLogNumberOfLogRecords, EvtNext, EvtOpenChannelPath, EvtOpenLog,
                EvtQueryStatuses, EvtRender, EvtRenderEventXml, EvtSubscribe, EvtSubscribeStrict,
                EvtSubscribeToFutureEvents, EvtVarTypeUInt32,
            },
            Threading::{CreateEventW, ResetEvent, WaitForSingleObject},
        },
    },
    w,
};

struct EventHandle(EVT_HANDLE);

impl Drop for EventHandle {
    fn drop(&mut self) {
        // SAFETY: Each non-null subscription or record has exactly one owner.
        unsafe { EvtClose(self.0) };
    }
}

pub struct Subscription {
    // Close the subscription before releasing its notification event.
    subscription: EventHandle,
    channel: EventHandle,
    signal: OwnedHandle,
    drained: bool,
    checked: Instant,
    buffer: Vec<u16>,
}

const POLL_MS: u32 = 40;

// The fault fixture owns both ends of an anonymous pipe. Keep the writer
// open and idle until the supervisor terminates this worker. Never point
// the pending request at a disk, volume, service or external pipe.
pub fn pending_read(ready: impl FnOnce() -> io::Result<()>) -> io::Result<()> {
    use std::{io::Read, thread};
    use windows_sys::Win32::System::Threading::GetThreadIOPendingFlag;

    let (mut reader, writer) = io::pipe()?;
    let (started, wait) = std::sync::mpsc::channel();
    let blocked = thread::Builder::new().spawn(move || {
        let _ = started.send(());
        reader.read_exact(&mut [0])
    })?;
    wait.recv_timeout(Duration::from_millis(500))
        .map_err(|_| io::ErrorKind::TimedOut)?;
    let start = Instant::now();
    loop {
        let mut pending = 0;
        // SAFETY: This is our own live JoinHandle and a writable BOOL.
        if unsafe { GetThreadIOPendingFlag(blocked.as_raw_handle(), &mut pending) } == 0 {
            return Err(io::Error::last_os_error());
        }
        if pending != 0 {
            break;
        }
        if blocked.is_finished() || start.elapsed() >= Duration::from_millis(500) {
            return Err(io::ErrorKind::TimedOut.into());
        }
        thread::sleep(Duration::from_millis(1));
    }
    if let Err(error) = ready() {
        drop(writer);
        let _ = blocked.join();
        return Err(error);
    }
    let _ = blocked.join();
    drop(writer);
    Err(io::ErrorKind::UnexpectedEof.into())
}

#[test]
fn anonymous_pipe_read_reaches_pending_io() {
    let err = pending_read(|| Err(io::ErrorKind::Interrupted.into())).unwrap_err();
    assert_eq!(err.kind(), io::ErrorKind::Interrupted);
}

impl Subscription {
    pub fn open(query: &str) -> io::Result<Self> {
        Self::subscribe(query, EvtSubscribeToFutureEvents)
    }

    fn subscribe(query: &str, origin: u32) -> io::Result<Self> {
        let query: Vec<_> = query.encode_utf16().chain([0]).collect();
        // Start with a real enumeration, including future-only subscriptions.
        // SAFETY: Unnamed, initially signalled manual-reset event, no inheritance.
        let signal = unsafe { CreateEventW(null(), 1, 1, null()) };
        if signal.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: CreateEventW returned a new handle owned by this thread.
        let signal = unsafe { OwnedHandle::from_raw_handle(signal) };
        // SAFETY: Local event log channel name only, never a log file path.
        let channel = unsafe { EvtOpenLog(0, w!("System"), EvtOpenChannelPath) };
        if channel == 0 {
            return Err(io::Error::last_os_error());
        }
        let channel = EventHandle(channel);
        // SAFETY: Both strings are NUL-terminated. Pull mode retains only the
        // notification handle, which outlives the subscription. No callback.
        let subscription = unsafe {
            EvtSubscribe(
                0,
                signal.as_raw_handle(),
                w!("System"),
                query.as_ptr(),
                0,
                null(),
                None,
                origin | EvtSubscribeStrict,
            )
        };
        if subscription == 0 {
            return Err(io::Error::last_os_error());
        }
        let source = Self {
            subscription: EventHandle(subscription),
            channel,
            signal,
            drained: false,
            checked: Instant::now(),
            buffer: vec![0; 128 * 1024],
        };
        source.check_status()?;
        Ok(source)
    }

    fn check_status(&self) -> io::Result<()> {
        let mut buffer = [EVT_VARIANT::default(); 4];
        let mut used = 0;
        // Verify access to the live channel as well as the query's status.
        // No particular event or increase in the record count is required.
        // SAFETY: The fixed-size scalar fits in a single aligned variant.
        if unsafe {
            EvtGetLogInfo(
                self.channel.0,
                EvtLogNumberOfLogRecords,
                size_of::<EVT_VARIANT>() as u32,
                buffer.as_mut_ptr(),
                &mut used,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: The aligned buffer holds a variant and the channel status array.
        if unsafe {
            EvtGetQueryInfo(
                self.subscription.0,
                EvtQueryStatuses,
                size_of_val(&buffer) as u32,
                buffer.as_mut_ptr(),
                &mut used,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        if !(size_of::<EVT_VARIANT>()..=size_of_val(&buffer)).contains(&(used as usize)) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let status = &buffer[0];
        if status.Type != EVT_VARIANT_TYPE_ARRAY | EvtVarTypeUInt32 as u32 || status.Count == 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        // SAFETY: The tag above selects the DWORD array member.
        let ptr = unsafe { status.Anonymous.UInt32Arr };
        let count = status.Count as usize;
        let start = buffer.as_ptr().addr();
        let end = start + used as usize;
        if !ptr.is_aligned()
            || ptr.addr() < start + size_of::<EVT_VARIANT>()
            || count > end.saturating_sub(ptr.addr()) / size_of::<u32>()
        {
            return Err(io::ErrorKind::InvalidData.into());
        }
        // SAFETY: EvtQueryStatuses supplies Count DWORDs in the caller's buffer,
        // alive for this entire check. The array type was verified above.
        let codes = unsafe { std::slice::from_raw_parts(ptr, count) };
        if let Some(&code) = codes.iter().find(|&&code| code != 0) {
            return Err(io::Error::from_raw_os_error(code as i32));
        }
        Ok(())
    }

    pub fn next_xml(&mut self) -> io::Result<Option<String>> {
        // A busy channel may never hit an empty batch. Successful rendering
        // alone cannot vouch for the subscription status of every selector.
        if self.checked.elapsed() >= Duration::from_millis(POLL_MS.into()) {
            self.check_status()?;
            self.checked = Instant::now();
        }
        // Once drained, another EvtNext before notification is an invalid
        // operation. Verify subscription status while waiting on a quiet log.
        if self.drained {
            // SAFETY: The signal is live and exclusively owned by this subscription.
            match unsafe { WaitForSingleObject(self.signal.as_raw_handle(), POLL_MS) } {
                WAIT_OBJECT_0 => {}
                WAIT_TIMEOUT => {
                    self.check_status()?;
                    self.checked = Instant::now();
                    return Ok(None);
                }
                _ => return Err(io::Error::last_os_error()),
            }
        }
        let result = self.read_event(self.subscription.0)?;
        if result.is_none() {
            // Follow the Windows pull model. Only ERROR_NO_MORE_ITEMS
            // completes a batch. A timeout must never reset the signal.
            // SAFETY: This thread owns the manual-reset notification handle.
            if unsafe { ResetEvent(self.signal.as_raw_handle()) } == 0 {
                return Err(io::Error::last_os_error());
            }
        }
        self.drained = result.is_none();
        Ok(result)
    }

    fn read_event(&mut self, input: EVT_HANDLE) -> io::Result<Option<String>> {
        let mut record = 0;
        let mut count = 0;
        // SAFETY: Space for exactly one event and the returned count.
        if unsafe { EvtNext(input, 1, &mut record, POLL_MS, 0, &mut count) } == 0 {
            require_end_of_batch(io::Error::last_os_error())?;
            self.check_status()?;
            self.checked = Instant::now();
            return Ok(None);
        }
        if record == 0 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let record = EventHandle(record);
        if count != 1 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let mut bytes = 0;
        let mut properties = 0;
        // SAFETY: The buffer is aligned for UTF-16 and its capacity is given in
        // bytes. Fail closed on oversize records instead of allocating on demand.
        let ok = unsafe {
            EvtRender(
                0,
                record.0,
                EvtRenderEventXml,
                (self.buffer.len() * 2) as u32,
                self.buffer.as_mut_ptr().cast(),
                &mut bytes,
                &mut properties,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        rendered_xml(&self.buffer, bytes).map(Some)
    }
}

fn rendered_xml(buffer: &[u16], bytes: u32) -> io::Result<String> {
    let xml = buffer
        .get(..bytes as usize / 2)
        .filter(|_| bytes.is_multiple_of(2))
        .and_then(|s| s.strip_suffix(&[0]))
        .filter(|s| !s.is_empty() && !s.contains(&0))
        .ok_or(io::ErrorKind::InvalidData)?;
    String::from_utf16(xml).map_err(|_| io::ErrorKind::InvalidData.into())
}

fn require_end_of_batch(error: io::Error) -> io::Result<()> {
    if error.raw_os_error() == Some(ERROR_NO_MORE_ITEMS as i32) {
        Ok(())
    } else {
        Err(error)
    }
}

#[test]
fn enumeration_timeout_cannot_confirm_an_empty_batch() {
    use windows_sys::Win32::Foundation::{ERROR_INVALID_HANDLE, ERROR_TIMEOUT};
    assert!(require_end_of_batch(io::Error::from_raw_os_error(ERROR_NO_MORE_ITEMS as i32)).is_ok());
    for code in [ERROR_TIMEOUT, ERROR_INVALID_HANDLE] {
        let error = require_end_of_batch(io::Error::from_raw_os_error(code as i32)).unwrap_err();
        assert_eq!(error.raw_os_error(), Some(code as i32));
    }
}

#[test]
fn render_rejects_truncation_invalid_utf16_and_hidden_suffixes() {
    let buf = [65, 0, 66, 0];
    assert_eq!(rendered_xml(&buf, 4).unwrap(), "A");
    for bytes in [0, 2, 3, 5, 6, 8, 10] {
        assert!(rendered_xml(&buf, bytes).is_err());
    }
    assert!(rendered_xml(&[0], 2).is_err());
    assert!(rendered_xml(&[0xD800, 0], 4).is_err());
}

#[test]
#[ignore = "opt-in, requires one existing informational NTFS 98 record in System"]
fn live_render_one_informational_record() {
    use windows_sys::Win32::System::EventLog::EvtSubscribeStartAtOldestRecord;

    // Exercise EvtNext and EvtRender without writing an event or logging its contents.
    let mut sub = Subscription::subscribe(
        "*[System[Provider[@Name='Microsoft-Windows-Ntfs'] and EventID=98 and Level=4]]",
        EvtSubscribeStartAtOldestRecord,
    )
    .unwrap();
    for _ in 0..25 {
        if let Some(xml) = sub.next_xml().unwrap() {
            let doc = roxmltree::Document::parse(&xml).unwrap();
            assert!(
                doc.descendants()
                    .any(|n| n.has_tag_name("EventID") && n.text() == Some("98"))
            );
            return;
        }
    }
    panic!("no matching informational event");
}
