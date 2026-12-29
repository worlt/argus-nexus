//! Fixed hosted-runner fixture only. No user-supplied path or grant.
use std::{
    env,
    fs::{self, File},
    io::Write,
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

// A detached image has no device path. Only the retirement check may
// request that state, and it must independently prove the image is offline.
fn image_id(path: PathBuf, disk: Option<u32>) -> Result<(u128, u128)> {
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
    // The owned handle lives through all queries. The union member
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
        if let Some(disk) = disk {
            GetVirtualDiskPhysicalPath(handle, &mut bytes, PWSTR(physical.as_mut_ptr()))
                .ok()
                .map_err(code)
                .inspect_err(|e| eprintln!("lab stage=image-path code={e}"))?;
            if !wide_text(&physical)?.eq_ignore_ascii_case(&format!(r"\\.\PhysicalDrive{disk}")) {
                return Err(CHANGED);
            }
        } else {
            let mut state = GET_VIRTUAL_DISK_INFO {
                Version: GET_VIRTUAL_DISK_INFO_IS_LOADED,
                ..Default::default()
            };
            GetVirtualDiskInformation(handle, &mut size, &mut state, None)
                .ok()
                .map_err(code)
                .inspect_err(|e| eprintln!("lab stage=image-state code={e}"))?;
            if state.Anonymous.IsLoaded.as_bool() {
                return Err(CHANGED);
            }
            size = size_of_val(&info) as u32;
        }
        GetVirtualDiskInformation(handle, &mut size, &mut info, None)
            .ok()
            .map_err(code)
            .inspect_err(|e| eprintln!("lab stage=image-id code={e}"))?;
        let id = info.Anonymous.Identifier.to_u128();
        // Collect the virtual disk creation ID independently. A matching
        // creation ID alone cannot override a changed image identifier.
        let mut creation = GET_VIRTUAL_DISK_INFO {
            Version: GET_VIRTUAL_DISK_INFO_VIRTUAL_DISK_ID,
            ..Default::default()
        };
        size = size_of_val(&creation) as u32;
        GetVirtualDiskInformation(handle, &mut size, &mut creation, None)
            .ok()
            .map_err(code)
            .inspect_err(|e| eprintln!("lab stage=creation-id code={e}"))?;
        let created = creation.Anonymous.VirtualDiskId.to_u128();
        (id != 0 && created != 0)
            .then_some((id, created))
            .ok_or(CHANGED)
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
    creation: u128,
}

struct Fixture {
    path: PathBuf,
    pin: PathBuf,
    letter: char,
    disk: u32,
    partition: u32,
}

impl Binding {
    pub fn for_read() -> Result<Self> {
        let phase = field("ARGUS_MFT_PHASE")?;
        if !matches!(phase.as_str(), "original" | "remounted") {
            return Err(5);
        }
        Self::capture()
    }

    pub fn capture() -> Result<Self> {
        let (binding, path) = Self::measure(Self::fixture()?)
            .inspect_err(|e| eprintln!("lab stage=capture code={e}"))?;
        if path.extension().is_some_and(|p| p == "original")
            && (path
                .with_extension("detached")
                .try_exists()
                .map_err(|_| CHANGED)?
                || path
                    .with_extension("remounted")
                    .try_exists()
                    .map_err(|_| CHANGED)?)
        {
            return Err(CHANGED);
        }
        if fs::read_to_string(path).map_err(|_| CHANGED)? != binding.stamp() {
            eprintln!("lab stage=pin-mismatch");
            return Err(CHANGED);
        }
        Ok(binding)
    }

    // No worker and no mounted volume here. Preserve the old stamp solely
    // for comparison. A failed check must never create a new usable pin.
    pub fn detached() -> Result<()> {
        let Fixture { path, pin, .. } = Self::fixture()?;
        if !pin.extension().is_some_and(|p| p == "original")
            || pin
                .with_extension("active")
                .try_exists()
                .map_err(|_| CHANGED)?
        {
            return Err(5);
        }
        let old = fs::read_to_string(&pin).map_err(|_| CHANGED)?;
        let (image, creation) = image_id(path, None)?;
        Self::compare_detached(&old, image, creation)?;
        File::create_new(pin.with_extension("detached"))
            .and_then(|mut f| f.write_all(old.as_bytes()))
            .map_err(|_| CHANGED)
    }

    fn compare_detached(old: &str, image: u128, creation: u128) -> Result<()> {
        let fields: Vec<_> = old.split(':').collect();
        let [prev_image, _, _, "1", _, _, _, prev_creation, "R"] = fields.as_slice() else {
            return Err(CHANGED);
        };
        let same_image = *prev_image == image.to_string();
        let same_creation = *prev_creation == creation.to_string();
        eprintln!("lab stage=detached same-image={same_image} same-creation={same_creation}");
        (same_image && same_creation && image != 0 && creation != 0)
            .then_some(())
            .ok_or(CHANGED)
    }

    // Each mount has one private, write-once pin. Never learn a new identity
    // inside a read session. The peer may only be inspected, never sampled.
    pub fn pin() -> Result<()> {
        let (binding, path) = Self::measure(Self::fixture()?)
            .inspect_err(|e| eprintln!("lab stage=measure code={e}"))?;
        let phase = field("ARGUS_MFT_PHASE")?;
        if phase != "original" {
            let previous = match phase.as_str() {
                "remounted" | "peer" => "original",
                "reused" => "peer",
                _ => return Err(5),
            };
            let old = fs::read_to_string(path.with_extension(previous)).map_err(|_| {
                eprintln!("lab stage=previous-pin");
                CHANGED
            })?;
            if phase == "remounted"
                && fs::read_to_string(path.with_extension("detached")).map_err(|_| CHANGED)? != old
            {
                return Err(CHANGED);
            }
            let comparison = binding.compare_mount(&old, &phase);
            // Collect both pieces of evidence even on refusal. No raw read
            // or pin is allowed unless both independently succeed.
            let notice = binding.require_notice();
            eprintln!(
                "lab stage=continuity matched={} ntfs98={}",
                comparison.is_ok(),
                notice.is_ok()
            );
            comparison?;
            notice?;
        } else {
            binding.require_notice()?;
        }
        binding
            .verify()
            .inspect_err(|_| eprintln!("lab stage=pin-recheck"))?;
        File::create_new(path)
            .and_then(|mut f| f.write_all(binding.stamp().as_bytes()))
            .map_err(|_| {
                eprintln!("lab stage=pin-save");
                CHANGED
            })
    }

    fn compare_mount(&self, old: &str, phase: &str) -> Result<()> {
        let fresh = self.stamp();
        let fields: Vec<_> = old.split(':').collect();
        let [
            image,
            disk,
            instance,
            partition,
            guid,
            serial,
            device,
            creation,
            letter,
        ] = <[&str; 9]>::try_from(fields).map_err(|_| CHANGED)?;
        if [
            image, disk, instance, partition, guid, serial, device, creation, letter,
        ]
        .contains(&"")
        {
            return Err(CHANGED);
        }
        let same_image = image == self.image.to_string();
        let same_disk = disk == self.disk.to_string();
        let same_guid = guid.eq_ignore_ascii_case(&self.volume.guid);
        let same_serial = serial == self.volume.serial.to_string();
        let same_device = device == self.device.to_string();
        let same_creation = creation == self.creation.to_string();
        let same_partition = partition == self.partition.to_string();
        let same_instance = instance == self.instance.to_string();
        let same_letter = letter == self.letter.to_string();
        eprintln!(
            "lab stage=compare same-image={same_image} same-creation={same_creation} same-disk={same_disk} same-instance={same_instance} same-partition={same_partition} same-guid={same_guid} same-serial={same_serial} same-device={same_device} same-letter={same_letter}"
        );
        let valid = match phase {
            // Windows may allocate a different disk number or device instance.
            "remounted" => {
                same_image
                    && same_creation
                    && same_guid
                    && same_serial
                    && letter == "R"
                    && self.letter == 'R'
            }
            // Both images are still attached. Their identities must be distinct.
            "peer" => {
                !same_image
                    && !same_creation
                    && !same_disk
                    && !same_guid
                    && !same_serial
                    && !same_device
                    && letter == "R"
                    && self.letter == 'S'
            }
            "reused" => {
                letter == "S"
                    && self.letter == 'R'
                    && old.strip_suffix(":S") == fresh.strip_suffix(":R")
            }
            _ => false,
        };
        (valid && same_partition).then_some(()).ok_or(CHANGED)
    }

    fn fixture() -> Result<Fixture> {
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
        let phase = field("ARGUS_MFT_PHASE")?;
        let suffix = match (phase.as_str(), letter) {
            ("original" | "remounted", 'R') => "",
            ("peer", 'S') | ("reused", 'R') => "-peer",
            _ => return Err(5),
        };
        let disk = number("EXPECTED_DISK")?;
        let partition = number("EXPECTED_PARTITION")?;
        if run == 0
            || attempt == 0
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
        let stem = dir.join(format!("argus-mft-{run}-{attempt}"));
        let path = dir.join(format!("argus-mft-{run}-{attempt}{suffix}.vhdx"));
        if std::path::Path::new(&field("ARGUS_MFT_IMAGE")?) != path {
            return Err(5);
        }
        Ok(Fixture {
            path,
            pin: stem.with_extension(phase),
            disk,
            partition,
            letter,
        })
    }

    fn measure(fixture: Fixture) -> Result<(Self, PathBuf)> {
        let Fixture {
            path,
            pin,
            disk,
            partition,
            letter,
        } = fixture;
        let (image, creation) = image_id(path, Some(disk))?;
        let physical = dos(&format!("PhysicalDrive{disk}"))
            .inspect_err(|_| eprintln!("lab stage=physical-device"))?;
        let instance = physical
            .strip_prefix(&format!(r"\Device\Harddisk{disk}\DR"))
            .ok_or(CHANGED)?
            .parse()
            .map_err(|_| CHANGED)?;
        let drive = Drive::read(letter).inspect_err(|e| eprintln!("lab stage=drive code={e}"))?;
        let volume = drive.ntfs.ok_or(CHANGED)?;
        if !volume.guid.eq_ignore_ascii_case(&field("EXPECTED_VOLUME")?)
            || drive.label != "ArgusSpaceTest"
            || volume.serial == 0
        {
            eprintln!(
                "lab stage=volume guid={} label={} serial={}",
                volume.guid.eq_ignore_ascii_case(&field("EXPECTED_VOLUME")?),
                drive.label == "ArgusSpaceTest",
                volume.serial != 0
            );
            return Err(CHANGED);
        }
        let name = volume
            .guid
            .strip_prefix(r"\\?\")
            .and_then(|s| s.strip_suffix('\\'))
            .ok_or(CHANGED)?;
        let mapped = dos(name).inspect_err(|_| eprintln!("lab stage=guid-device"))?;
        let device = mapped
            .strip_prefix(r"\Device\HarddiskVolume")
            .ok_or(CHANGED)?
            .parse()
            .map_err(|_| CHANGED)?;
        if device == 0
            || mapped
                != dos(&format!("{letter}:"))
                    .inspect_err(|_| eprintln!("lab stage=letter-device"))?
        {
            eprintln!("lab stage=device-mismatch");
            return Err(CHANGED);
        }
        Ok((
            Self {
                volume,
                letter,
                disk,
                partition,
                device,
                instance,
                image,
                creation,
            },
            pin,
        ))
    }

    pub fn verify(&self) -> Result<()> {
        // Once pinned, any unavailable mapping also invalidates the binding.
        if *self
            != Self::fixture()
                .and_then(Self::measure)
                .map_err(|_| CHANGED)?
                .0
        {
            return Err(CHANGED);
        }
        Ok(())
    }

    pub fn require_notice(&self) -> Result<()> {
        let mut candidates = 0;
        for _ in 0..12 {
            let (matched, seen) = self.mount_notice().ok_or_else(|| {
                eprintln!("lab stage=ntfs98 invalid-query-or-record");
                CHANGED
            })?;
            if matched {
                return Ok(());
            }
            candidates = candidates.max(seen);
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        eprintln!("lab stage=ntfs98 candidates={candidates} matched=false");
        Err(CHANGED)
    }

    // Evidence from NTFS itself, independent of the custom
    // delivery marker. Only inspect informational events since image creation.
    fn mount_notice(&self) -> Option<(bool, usize)> {
        use windows_sys::Win32::System::EventLog::EvtSubscribeStartAtOldestRecord;
        let after = field("LAB_AFTER_RECORD").ok()?.parse::<u64>().ok()?;
        let query = format!(
            "*[System[Provider[@Name='Microsoft-Windows-Ntfs'] and EventID=98 and Level=4 and EventRecordID > {after}]]"
        );
        let mut sub =
            super::Subscription::subscribe(&query, EvtSubscribeStartAtOldestRecord).ok()?;
        let device = format!(r"\Device\HarddiskVolume{}", self.device);
        for seen in 0..16 {
            let Some(xml) = sub.next_xml().ok()? else {
                return Some((false, seen));
            };
            if Self::notice_matches(&xml, &device)? {
                return Some((true, seen + 1));
            }
        }
        None
    }

    // The subscription filters provider, event ID, level and cursor. Do not
    // accept duplicated, nested or ambiguous target fields in the payload.
    fn notice_matches(xml: &str, device: &str) -> Option<bool> {
        let doc = roxmltree::Document::parse(xml).ok()?;
        let event = doc.root_element();
        let mut payloads = event.children().filter(|n| n.has_tag_name("EventData"));
        let payload = payloads.next()?;
        if !event.has_tag_name("Event") || payloads.next().is_some() {
            return None;
        }
        let mut names = payload
            .children()
            .filter(|n| n.has_tag_name("Data") && n.attribute("Name") == Some("DeviceName"));
        let name = names.next()?;
        if names.next().is_some() || name.children().count() != 1 || !name.first_child()?.is_text()
        {
            return None;
        }
        Some(name.text()? == device)
    }

    // Private parent/child comparison only. Never print this value.
    pub fn stamp(&self) -> String {
        format!(
            "{}:{}:{}:{}:{}:{}:{}:{}:{}",
            self.image,
            self.disk,
            self.instance,
            self.partition,
            self.volume.guid,
            self.volume.serial,
            self.device,
            self.creation,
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

// Own both native handles on the subscription thread. The caller verifies
// continuity before classifying records from either path.
pub struct SystemLog {
    live: super::Subscription,
    query: Option<super::EventHandle>,
}

impl SystemLog {
    pub fn disconnect(self) -> std::io::Result<()> {
        let subscription = std::mem::ManuallyDrop::new(self.live.subscription);
        // SAFETY: Consume the sole owner on the subscription thread. The
        // notification event stays alive until the handle has been closed.
        if unsafe { windows_sys::Win32::System::EventLog::EvtClose(subscription.0) } == 0 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(())
    }

    pub fn open() -> std::io::Result<(Self, u64)> {
        let cursor = env::var("LAB_CURSOR")
            .ok()
            .and_then(|s| s.parse::<u64>().ok())
            .filter(|&id| id > 0)
            .ok_or(std::io::ErrorKind::InvalidInput)?;
        let live = super::Subscription::open("*")?;
        Ok((Self { live, query: None }, cursor))
    }

    pub fn live(&mut self) -> std::io::Result<Option<String>> {
        self.live.next_xml()
    }

    pub fn seek(&mut self, cursor: u64) -> std::io::Result<()> {
        use windows_sys::Win32::System::EventLog::{
            EvtQuery, EvtQueryChannelPath, EvtQueryForwardDirection,
        };
        let xpath: Vec<u16> = format!("*[System[EventRecordID >= {cursor}]]")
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
        self.query = Some(super::EventHandle(handle));
        Ok(())
    }

    pub fn replay(&mut self) -> std::io::Result<Option<String>> {
        let handle = self
            .query
            .as_ref()
            .ok_or(std::io::ErrorKind::InvalidData)?
            .0;
        let result = self.live.read_event(handle)?;
        if result.is_none() {
            self.query = None;
        }
        Ok(result)
    }
}

// Informational test records only. Never impersonate a storage provider.
pub fn signal(id: u32, message: &str) -> Result<()> {
    if !(771..=777).contains(&id) {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Binding {
        Binding {
            volume: Volume {
                guid: r"\\?\Volume{test}\".into(),
                serial: 7,
            },
            letter: 'R',
            disk: 3,
            partition: 1,
            device: 42,
            instance: 11,
            image: 12,
            creation: 21,
        }
    }

    #[test]
    fn mount_notice_requires_one_exact_structured_device() {
        let check = |data: &str| {
            Binding::notice_matches(
                &format!("<Event><EventData>{data}</EventData></Event>"),
                r"\Device\HarddiskVolume42",
            )
        };
        let target = r#"<Data Name="DeviceName">\Device\HarddiskVolume42</Data>"#;
        assert_eq!(check(target), Some(true));
        assert_eq!(check(&target.replace("42", "420")), Some(false));
        assert_eq!(check(&target.replace("DeviceName", "Other")), None);
        assert_eq!(check(&target.repeat(2)), None);
        assert_eq!(check(&target.replace("42", "42<More/>")), None);
        assert_eq!(check(&format!("<Nested>{target}</Nested>")), None);
        assert_eq!(check("<"), None);
    }

    #[test]
    fn detached_image_must_match_both_original_ids_before_remount() {
        let old = fixture().stamp();
        assert_eq!(Binding::compare_detached(&old, 12, 21), Ok(()));
        for (image, creation) in [(12, 9), (8, 21), (21, 12), (0, 0)] {
            assert_eq!(
                Binding::compare_detached(&old, image, creation),
                Err(CHANGED)
            );
        }
        for bad in ["", &old.replace(":R", ":S"), &format!("{old}:R")] {
            assert_eq!(Binding::compare_detached(bad, 12, 21), Err(CHANGED));
        }
    }

    #[test]
    fn creation_and_image_identifiers_are_independently_required() {
        let original = fixture().stamp();
        for changed in [
            Binding {
                image: 13,
                ..fixture()
            },
            Binding {
                creation: 22,
                ..fixture()
            },
        ] {
            assert_eq!(changed.compare_mount(&original, "remounted"), Err(CHANGED));
        }
    }

    #[test]
    fn remount_allows_new_device_numbers_but_not_a_different_image_or_volume() {
        let old = fixture().stamp();
        let mut new = Binding {
            disk: 5,
            device: 55,
            instance: 17,
            ..fixture()
        };
        assert!(new.compare_mount(&old, "remounted").is_ok());
        for field in [0, 3, 4, 5, 7, 8] {
            let mut parts: Vec<_> = old.split(':').collect();
            parts[field] = "other";
            assert_eq!(
                new.compare_mount(&parts.join(":"), "remounted"),
                Err(CHANGED)
            );
        }
        new.volume.serial += 1;
        assert_eq!(new.compare_mount(&old, "remounted"), Err(CHANGED));
        assert_eq!(new.compare_mount("", "remounted"), Err(CHANGED));
    }

    #[test]
    fn replacement_requires_distinct_images_and_only_the_peer_letter_may_move() {
        let old = fixture().stamp();
        let mut peer = Binding {
            volume: Volume {
                guid: r"\\?\Volume{peer}\".into(),
                serial: 8,
            },
            letter: 'S',
            disk: 4,
            partition: 1,
            device: 43,
            instance: 12,
            image: 13,
            creation: 22,
        };
        assert!(peer.compare_mount(&old, "peer").is_ok());
        assert_eq!(fixture().compare_mount(&old, "peer"), Err(CHANGED));
        let pinned = peer.stamp();
        peer.letter = 'R';
        assert!(peer.compare_mount(&pinned, "reused").is_ok());
        assert_eq!(peer.compare_mount(&old, "reused"), Err(CHANGED));
        for field in 0..8 {
            let mut parts: Vec<_> = pinned.split(':').collect();
            parts[field] = "other";
            assert_eq!(peer.compare_mount(&parts.join(":"), "reused"), Err(CHANGED));
        }
    }
}
