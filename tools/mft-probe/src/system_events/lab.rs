//! Fixed hosted-runner fixture only. No user-supplied path or grant.
use std::{
    env,
    os::windows::io::{FromRawHandle, OwnedHandle},
    path::PathBuf,
    ptr::null,
};
use windows::{
    Win32::{
        Foundation::HANDLE,
        Storage::{FileSystem::*, Vhd::*},
    },
    core::{HSTRING, PWSTR},
};
use windows_sys::{
    Win32::System::EventLog::{
        DeregisterEventSource, EVENTLOG_INFORMATION_TYPE, RegisterEventSourceW, ReportEventW,
    },
    w,
};

type Result<T> = std::result::Result<T, u32>;
const CHANGED: u32 = 1167;
pub fn code(error: windows::core::Error) -> u32 {
    error.code().0 as u32 & 0xffff
}
fn field(name: &str) -> Result<String> {
    env::var(name).map_err(|_| 5u32)
}

fn wide_text(buf: &[u16]) -> Result<String> {
    let end = buf.iter().position(|&u| u == 0).ok_or(CHANGED)?;
    String::from_utf16(&buf[..end]).map_err(|_| CHANGED)
}

#[derive(Clone, PartialEq, Eq)]
pub struct Volume {
    pub guid: String,
    pub serial: u32,
}
pub struct Drive {
    pub ntfs: Option<Volume>,
    pub label: String,
}
impl Drive {
    pub fn read(letter: char) -> Result<Self> {
        if !('R'..='Z').contains(&letter) {
            return Err(5);
        }
        let root = HSTRING::from(format!("{letter}:\\"));
        let mut fs = [0; 32];
        let mut name = [0; 261];
        let mut serial = 0;
        let mut guid = [0; 64];
        // SAFETY: The mount point is terminated, and each output slice lives
        // through its synchronous call. No enumeration of other volumes.
        unsafe {
            GetVolumeNameForVolumeMountPointW(&root, &mut guid).map_err(code)?;
            GetVolumeInformationW(
                &root,
                Some(&mut name),
                Some(&mut serial),
                None,
                None,
                Some(&mut fs),
            )
            .map_err(code)?;
        }
        Ok(Self {
            label: wide_text(&name)?,
            ntfs: (wide_text(&fs)? == "NTFS").then_some(Volume {
                guid: wide_text(&guid)?,
                serial,
            }),
        })
    }
}

fn dos(name: &str) -> Result<String> {
    let mut buf = [0; 512];
    // SAFETY: Request exactly one named device. Reject ambiguous mappings.
    let n = unsafe { QueryDosDeviceW(&HSTRING::from(name), Some(&mut buf)) } as usize;
    let data = buf.get(..n).ok_or(CHANGED)?;
    let value = wide_text(data)?;
    if value.is_empty() || data[value.encode_utf16().count()..].iter().any(|&u| u != 0) {
        return Err(CHANGED);
    }
    Ok(value)
}

fn image_id(path: PathBuf, disk: u32) -> Result<u128> {
    let kind = VIRTUAL_STORAGE_TYPE {
        DeviceId: VIRTUAL_STORAGE_TYPE_DEVICE_VHDX,
        VendorId: VIRTUAL_STORAGE_TYPE_VENDOR_MICROSOFT,
    };
    let mut handle = HANDLE::default();
    let params = OPEN_VIRTUAL_DISK_PARAMETERS {
        Version: OPEN_VIRTUAL_DISK_VERSION_2,
        Anonymous: OPEN_VIRTUAL_DISK_PARAMETERS_0 {
            Version2: OPEN_VIRTUAL_DISK_PARAMETERS_0_1 {
                GetInfoOnly: true.into(),
                ReadOnly: true.into(),
                ..Default::default()
            },
        },
    };
    let mut info = GET_VIRTUAL_DISK_INFO {
        Version: GET_VIRTUAL_DISK_INFO_IDENTIFIER,
        ..Default::default()
    };
    let mut physical = [0u16; 128];
    let mut size = size_of_val(&info) as u32;
    let mut bytes = size_of_val(&physical) as u32;
    // SAFETY: Version 2 requests information only with no access mask.
    // The owned handle lives through both queries. The union member
    // corresponds to the requested information class.
    unsafe {
        OpenVirtualDisk(
            &kind,
            &HSTRING::from(path.as_os_str()),
            VIRTUAL_DISK_ACCESS_NONE,
            OPEN_VIRTUAL_DISK_FLAG_NONE,
            Some(&params),
            &mut handle,
        )
        .ok()
        .map_err(code)
        .inspect_err(|e| eprintln!("lab stage=image-open code={e}"))?;
        let _owner = OwnedHandle::from_raw_handle(handle.0);
        GetVirtualDiskPhysicalPath(handle, &mut bytes, PWSTR(physical.as_mut_ptr()))
            .ok()
            .map_err(code)
            .inspect_err(|e| eprintln!("lab stage=image-path code={e}"))?;
        if !wide_text(&physical)?.eq_ignore_ascii_case(&format!(r"\\.\PhysicalDrive{disk}")) {
            return Err(CHANGED);
        }
        GetVirtualDiskInformation(handle, &mut size, &mut info, None)
            .ok()
            .map_err(code)
            .inspect_err(|e| eprintln!("lab stage=image-id code={e}"))?;
        let id = info.Anonymous.Identifier.to_u128();
        (id != 0).then_some(id).ok_or(CHANGED)
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Binding {
    pub volume: Volume,
    pub letter: char,
    pub disk: u32,
    pub partition: u32,
    pub device: u32,
    instance: u32,
    image: u128,
}

impl Binding {
    pub fn capture() -> Result<Self> {
        for (name, value) in [
            ("GITHUB_ACTIONS", "true"),
            ("GITHUB_EVENT_NAME", "workflow_dispatch"),
            ("GITHUB_REPOSITORY", "worlt/argus-nexus"),
            ("RUNNER_OS", "Windows"),
            ("RUNNER_ENVIRONMENT", "github-hosted"),
            ("ARGUS_LAB", "vhdx-sample"),
        ] {
            if field(name)? != value {
                return Err(5);
            }
        }
        let number = |name| field(name)?.parse::<u32>().map_err(|_| 5u32);
        let run = field("GITHUB_RUN_ID")?.parse::<u64>().map_err(|_| 5u32)?;
        let attempt = number("GITHUB_RUN_ATTEMPT")?;
        let letter = field("TEST_DRIVE")?.parse::<char>().map_err(|_| 5u32)?;
        let disk = number("EXPECTED_DISK")?;
        let partition = number("EXPECTED_PARTITION")?;
        if run == 0
            || attempt == 0
            || !('R'..='Z').contains(&letter)
            || disk == 0
            || partition != 1
            || field("SystemDrive")?.eq_ignore_ascii_case(&format!("{letter}:"))
        {
            return Err(5);
        }
        let dir = PathBuf::from(field("RUNNER_TEMP")?);
        if !dir.is_absolute() || dir.to_string_lossy().starts_with(r"\\") {
            return Err(5);
        }
        let image = image_id(dir.join(format!("argus-mft-{run}-{attempt}.vhdx")), disk)?;
        let physical = dos(&format!("PhysicalDrive{disk}"))?;
        let instance = physical
            .strip_prefix(&format!(r"\Device\Harddisk{disk}\DR"))
            .ok_or(CHANGED)?
            .parse()
            .map_err(|_| CHANGED)?;
        let drive = Drive::read(letter)?;
        let volume = drive.ntfs.ok_or(CHANGED)?;
        if !volume.guid.eq_ignore_ascii_case(&field("EXPECTED_VOLUME")?)
            || drive.label != "ArgusSpaceTest"
            || volume.serial == 0
        {
            return Err(CHANGED);
        }
        let name = volume
            .guid
            .strip_prefix(r"\\?\")
            .and_then(|s| s.strip_suffix('\\'))
            .ok_or(CHANGED)?;
        let mapped = dos(name)?;
        let device = mapped
            .strip_prefix(r"\Device\HarddiskVolume")
            .ok_or(CHANGED)?
            .parse()
            .map_err(|_| CHANGED)?;
        if device == 0 || mapped != dos(&format!("{letter}:"))? {
            return Err(CHANGED);
        }
        Ok(Self {
            volume,
            letter,
            disk,
            partition,
            device,
            instance,
            image,
        })
    }

    pub fn verify(&self) -> Result<()> {
        if *self != Self::capture()? {
            return Err(CHANGED);
        }
        Ok(())
    }

    // Supplemental evidence from NTFS itself, independent of the custom
    // delivery marker. Only inspect informational events since image creation.
    pub fn mount_notice(&self) -> Option<bool> {
        use windows_sys::Win32::System::EventLog::EvtSubscribeStartAtOldestRecord;
        let after = field("LAB_AFTER_RECORD").ok()?.parse::<u64>().ok()?;
        let query = format!(
            "*[System[Provider[@Name='Microsoft-Windows-Ntfs'] and EventID=98 and Level=4 and EventRecordID > {after}]]"
        );
        let mut sub =
            super::Subscription::subscribe(&query, EvtSubscribeStartAtOldestRecord).ok()?;
        let device = format!(r"\Device\HarddiskVolume{}", self.device);
        for _ in 0..16 {
            let Some(xml) = sub.next_xml().ok()? else {
                return Some(false);
            };
            let doc = roxmltree::Document::parse(&xml).ok()?;
            if doc.descendants().any(|n| {
                n.has_tag_name("Data")
                    && n.attribute("Name") == Some("DeviceName")
                    && n.text() == Some(&device)
            }) {
                return Some(true);
            }
        }
        None
    }

    // Private parent/child comparison only. Never print this value.
    pub fn stamp(&self) -> String {
        format!(
            "{}:{}:{}:{}:{}:{}:{}:{}",
            self.image,
            self.disk,
            self.instance,
            self.partition,
            self.volume.guid,
            self.volume.serial,
            self.device,
            self.letter
        )
    }

    pub fn marker(&self, pid: u32) -> String {
        format!(
            r"lab-{pid} \Device\Harddisk{}\DR{} \Device\HarddiskVolume{} {}:",
            self.disk, self.instance, self.device, self.letter
        )
    }
}

// A quiet subscription alone does not prove the System journal is empty.
// Accept a contiguous prefix from either source. Every quiet poll must also
// find the last acknowledged record in a fresh forward query.
pub struct Journal {
    live: super::Subscription,
    query: Option<super::EventHandle>,
    cursor: u64,
}

fn record_id(xml: &str) -> std::io::Result<u64> {
    roxmltree::Document::parse(xml)
        .ok()
        .and_then(|doc| {
            let system = doc
                .root_element()
                .children()
                .find(|n| n.has_tag_name("System"))?;
            system
                .children()
                .find(|n| n.has_tag_name("EventRecordID"))?
                .text()?
                .parse()
                .ok()
        })
        .ok_or_else(|| std::io::ErrorKind::InvalidData.into())
}

impl Journal {
    pub fn open() -> std::io::Result<Self> {
        let cursor = env::var("LAB_CURSOR")
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|&id| id > 0)
            .ok_or(std::io::ErrorKind::InvalidInput)?;
        let live = super::Subscription::open("*")?;
        Ok(Self {
            live,
            query: None,
            cursor,
        })
    }

    fn catch_up(&mut self) -> std::io::Result<()> {
        use windows_sys::Win32::System::EventLog::{
            EvtQuery, EvtQueryChannelPath, EvtQueryForwardDirection,
        };
        let xpath: Vec<u16> = format!("*[System[EventRecordID >= {}]]", self.cursor)
            .encode_utf16()
            .chain([0])
            .collect();
        // SAFETY: Local channel and terminated numeric XPath. This thread
        // owns the query until the whole batch is consumed or discarded.
        let handle = unsafe {
            EvtQuery(
                0,
                w!("System"),
                xpath.as_ptr(),
                EvtQueryChannelPath | EvtQueryForwardDirection,
            )
        };
        if handle == 0 {
            return Err(std::io::Error::last_os_error());
        }
        let query = super::EventHandle(handle);
        let anchor = self
            .live
            .read_event(handle, super::POLL_MS)?
            .ok_or(std::io::ErrorKind::InvalidData)?;
        if record_id(&anchor)? != self.cursor {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        self.query = Some(query);
        Ok(())
    }

    pub fn next_xml(&mut self) -> std::io::Result<Option<String>> {
        if self.query.is_none() {
            if let Some(xml) = self.live.next_xml()? {
                let id = record_id(&xml)?;
                if self.cursor.checked_add(1) == Some(id) {
                    self.cursor = id;
                    return Ok(Some(xml));
                }
                // A delayed duplicate or a gap requires a fresh query.
            }
            self.catch_up()?;
        }
        let handle = self
            .query
            .as_ref()
            .ok_or(std::io::ErrorKind::InvalidData)?
            .0;
        let Some(xml) = self.live.read_event(handle, super::POLL_MS)? else {
            self.query = None;
            return Ok(None);
        };
        let id = record_id(&xml)?;
        if self.cursor.checked_add(1) != Some(id) {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        self.cursor = id;
        Ok(Some(xml))
    }
}

// Informational test records only. Never impersonate a storage provider.
pub fn signal(id: u32, message: &str) -> Result<()> {
    if !(771..=774).contains(&id) {
        return Err(5);
    }
    let value: Vec<u16> = message.encode_utf16().chain([0]).collect();
    // SAFETY: The registered source is private to this VM job. ReportEvent
    // borrows one terminated string. Always release the handle afterwards.
    unsafe {
        let source = RegisterEventSourceW(null(), w!("ArgusMftLab"));
        if source.is_null() {
            return Err(31);
        }
        let ok = ReportEventW(
            source,
            EVENTLOG_INFORMATION_TYPE,
            0,
            id,
            std::ptr::null_mut(),
            1,
            0,
            &value.as_ptr(),
            null(),
        );
        DeregisterEventSource(source);
        if ok == 0 {
            return Err(31);
        }
    }
    Ok(())
}
