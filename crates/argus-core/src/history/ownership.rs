//! Product and instance ownership for Nexus active-history directories.
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

pub const OWNER_FILE: &str = ".argus-nexus-owner.json";
const PURPOSE: &str = "active-history";
const LAYOUT_VERSION: u32 = 1;
const MAX_OWNER_BYTES: u64 = 4096;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NexusHistoryOwner {
    product_id: String,
    instance_id: String,
}

impl NexusHistoryOwner {
    pub fn new(product_id: impl Into<String>, instance_id: impl Into<String>) -> io::Result<Self> {
        let product_id = product_id.into().to_ascii_lowercase();
        let instance_id = instance_id.into().to_ascii_lowercase();
        if !valid_identifier(&product_id)
            || !valid_identifier(&instance_id)
            || (instance_id != product_id
                && !instance_id
                    .strip_prefix(&product_id)
                    .is_some_and(|suffix| suffix.starts_with('.')))
        {
            return Err(invalid());
        }
        Ok(Self {
            product_id,
            instance_id,
        })
    }

    pub fn product_id(&self) -> &str {
        &self.product_id
    }

    pub fn instance_id(&self) -> &str {
        &self.instance_id
    }

    fn record(&self) -> OwnerRecord {
        OwnerRecord {
            product_id: self.product_id.clone(),
            instance_id: self.instance_id.clone(),
            purpose: PURPOSE.into(),
            layout_version: LAYOUT_VERSION,
        }
    }
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct OwnerRecord {
    product_id: String,
    instance_id: String,
    purpose: String,
    layout_version: u32,
}

static ACTIVE_OWNER: OnceLock<NexusHistoryOwner> = OnceLock::new();

/// Fixes the product identity used by history operations for this process.
/// The application calls this only when the active identity source is Nexus.
pub fn activate(owner: NexusHistoryOwner) -> io::Result<()> {
    match ACTIVE_OWNER.set(owner.clone()) {
        Ok(()) => Ok(()),
        Err(_) if ACTIVE_OWNER.get() == Some(&owner) => Ok(()),
        Err(_) => Err(invalid()),
    }
}

pub(crate) fn active_owner() -> Option<NexusHistoryOwner> {
    #[cfg(test)]
    if let Some(owner) = TEST_ACTIVE_OWNER.with(|active| active.borrow().clone()) {
        return owner;
    }
    ACTIVE_OWNER.get().cloned()
}

pub(super) fn has_record(dir: &Path) -> io::Result<bool> {
    match fs::symlink_metadata(dir.join(OWNER_FILE)) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

pub(super) fn pin(dir: &Path, expected: &NexusHistoryOwner, exclusive: bool) -> io::Result<File> {
    #[cfg(windows)]
    use std::os::windows::fs::OpenOptionsExt;
    #[cfg(windows)]
    use windows::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;

    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    options
        .share_mode(if exclusive { 0 } else { 1 })
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0);
    #[cfg(not(windows))]
    let _ = exclusive;

    let mut file = options.open(dir.join(OWNER_FILE))?;
    validate_regular_file(&file)?;
    let len = file.metadata()?.len();
    if len == 0 || len > MAX_OWNER_BYTES {
        return Err(invalid());
    }
    let mut bytes = Vec::with_capacity(len as usize);
    Read::by_ref(&mut file)
        .take(MAX_OWNER_BYTES + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 != len {
        return Err(invalid());
    }
    let record: OwnerRecord = serde_json::from_slice(&bytes).map_err(|_| invalid())?;
    if record.layout_version != LAYOUT_VERSION
        || record.purpose != PURPOSE
        || record.product_id != expected.product_id
        || record.instance_id != expected.instance_id
    {
        return Err(invalid());
    }
    Ok(file)
}

pub(super) fn claim(dir: &Path, owner: &NexusHistoryOwner) -> io::Result<File> {
    let bytes = serde_json::to_vec(&owner.record()).map_err(|_| invalid())?;
    let path = dir.join(OWNER_FILE);
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows::Win32::Storage::FileSystem::FILE_FLAG_OPEN_REPARSE_POINT;
        options
            .share_mode(0)
            .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0);
    }
    let mut file = options.open(&path)?;
    let result = file.write_all(&bytes).and_then(|()| file.sync_all());
    drop(file);
    if let Err(error) = result {
        let _ = fs::remove_file(path);
        return Err(error);
    }
    pin(dir, owner, false)
}

pub(super) fn pin_directory(dir: &Path, _exclusive: bool) -> io::Result<File> {
    reject_reparse_components(dir)?;
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        use windows::Win32::Storage::FileSystem::{
            FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT,
        };
        options
            .share_mode(3)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS.0 | FILE_FLAG_OPEN_REPARSE_POINT.0);
    }
    let file = options.open(dir)?;
    let metadata = file.metadata()?;
    if !metadata.is_dir() || is_reparse_point(&metadata) {
        return Err(invalid());
    }
    Ok(file)
}

pub(super) fn validate_regular_file(file: &File) -> io::Result<()> {
    let metadata = file.metadata()?;
    if !metadata.is_file() || is_reparse_point(&metadata) || !has_single_link(file) {
        return Err(invalid());
    }
    Ok(())
}

pub(super) fn validate_path_components(path: &Path) -> io::Result<()> {
    reject_reparse_components(path)
}

pub(super) fn reject_reparse_file_path(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if !metadata.file_type().is_file() || is_reparse_point(&metadata) => {
            Err(invalid())
        }
        Ok(_) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error),
    }
}

fn reject_reparse_components(path: &Path) -> io::Result<()> {
    if !path.is_absolute() {
        return Err(invalid());
    }
    let absolute = std::path::absolute(path)?;
    let mut current = PathBuf::new();
    let components: Vec<_> = absolute.components().collect();
    for (index, component) in components.iter().enumerate() {
        match component {
            Component::CurDir => continue,
            Component::ParentDir => {
                current.pop();
                continue;
            }
            _ => current.push(component.as_os_str()),
        }
        match fs::symlink_metadata(&current) {
            Ok(metadata) => {
                if is_reparse_point(&metadata)
                    || (index + 1 < components.len() && !metadata.is_dir())
                {
                    return Err(invalid());
                }
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => break,
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

#[cfg(windows)]
fn is_reparse_point(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    use windows::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
    metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0
}

#[cfg(not(windows))]
fn is_reparse_point(metadata: &fs::Metadata) -> bool {
    metadata.file_type().is_symlink()
}

#[cfg(windows)]
fn has_single_link(file: &File) -> bool {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::Storage::FileSystem::GetFileInformationByHandle;

    let mut information = Default::default();
    unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut information) }.is_ok()
        && information.nNumberOfLinks == 1
}

#[cfg(unix)]
fn has_single_link(file: &File) -> bool {
    use std::os::unix::fs::MetadataExt;
    file.metadata().is_ok_and(|metadata| metadata.nlink() == 1)
}

#[cfg(not(any(windows, unix)))]
fn has_single_link(_file: &File) -> bool {
    true
}

fn valid_identifier(value: &str) -> bool {
    value.len() <= 128
        && value.contains('.')
        && value.split('.').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
        })
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "history ownership mismatch")
}

#[cfg(test)]
thread_local! {
    static TEST_ACTIVE_OWNER: std::cell::RefCell<Option<Option<NexusHistoryOwner>>> = const {
        std::cell::RefCell::new(None)
    };
}

#[cfg(test)]
pub(crate) fn with_test_owner<T>(
    owner: Option<NexusHistoryOwner>,
    action: impl FnOnce() -> T,
) -> T {
    struct Restore(Option<Option<NexusHistoryOwner>>);
    impl Drop for Restore {
        fn drop(&mut self) {
            TEST_ACTIVE_OWNER.with(|active| *active.borrow_mut() = self.0.take());
        }
    }

    let previous = TEST_ACTIVE_OWNER.with(|active| active.borrow_mut().replace(owner));
    let _restore = Restore(previous);
    action()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(tag: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "argus-nexus-history-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn fixture_owner(instance_id: &str) -> NexusHistoryOwner {
        NexusHistoryOwner::new("dev.worlt.argusnexus", instance_id).unwrap()
    }

    fn directory_contents(dir: &Path) -> Vec<(std::ffi::OsString, Vec<u8>)> {
        let mut contents = fs::read_dir(dir)
            .unwrap()
            .map(|entry| {
                let entry = entry.unwrap();
                (entry.file_name(), fs::read(entry.path()).unwrap())
            })
            .collect::<Vec<_>>();
        contents.sort_by(|left, right| left.0.cmp(&right.0));
        contents
    }

    fn create_owned_history(root: &Path, owner: &NexusHistoryOwner) -> PathBuf {
        let dir = root.join("history");
        with_test_owner(Some(owner.clone()), || {
            super::super::directory::prepare_directory(&dir, None).unwrap();
            let mut recorder = super::super::HistoryRecorder::start(dir.clone());
            let now = crate::history::maintenance::today() * crate::history::DAY_MS;
            recorder.record(&crate::history::tests::snapshot(
                now + 1000,
                2.0,
                Vec::new(),
            ));
        });
        dir
    }

    #[test]
    fn owner_requires_product_scoped_instance_identifiers() {
        let valid = NexusHistoryOwner::new(
            "dev.worlt.argusnexus",
            "dev.worlt.argusnexus.test.fixture-1",
        )
        .unwrap();
        assert_eq!(valid.product_id(), "dev.worlt.argusnexus");
        assert_eq!(valid.instance_id(), "dev.worlt.argusnexus.test.fixture-1");
        let case_variant = NexusHistoryOwner::new(
            "DEV.WORLT.ARGUSNEXUS",
            "DEV.WORLT.ARGUSNEXUS.TEST.FIXTURE-1",
        )
        .unwrap();
        assert_eq!(valid, case_variant);
        assert!(NexusHistoryOwner::new("dev.worlt.argusnexus", "dev.argus.taskmanager").is_err());
        assert!(
            NexusHistoryOwner::new("dev.worlt.argusnexus", "dev.worlt.argusnexus/other").is_err()
        );
    }

    #[test]
    fn owner_record_is_bounded_versioned_and_instance_specific() {
        let root = std::env::temp_dir().join(format!(
            "argus-history-owner-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let owner = NexusHistoryOwner::new("dev.worlt.argusnexus", "dev.worlt.argusnexus").unwrap();
        let file = claim(&root, &owner).unwrap();
        assert_eq!(
            serde_json::from_slice::<OwnerRecord>(&fs::read(root.join(OWNER_FILE)).unwrap())
                .unwrap()
                .layout_version,
            LAYOUT_VERSION
        );
        assert!(pin(&root, &owner, false).is_ok());
        let other = NexusHistoryOwner::new(
            "dev.worlt.argusnexus",
            "dev.worlt.argusnexus.test.fixture-2",
        )
        .unwrap();
        assert!(pin(&root, &other, false).is_err());
        drop(file);
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn owner_record_hard_links_are_rejected() {
        let root = std::env::temp_dir().join(format!(
            "argus-history-owner-hardlink-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&root).unwrap();
        let owner = NexusHistoryOwner::new("dev.worlt.argusnexus", "dev.worlt.argusnexus").unwrap();
        drop(claim(&root, &owner).unwrap());
        fs::hard_link(root.join(OWNER_FILE), root.join("owner-copy")).unwrap();
        assert!(pin(&root, &owner, false).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn active_history_paths_reject_other_instances_before_writing_or_cleaning() {
        let root = temp_root("instance-boundary");
        let first = fixture_owner("dev.worlt.argusnexus");
        let second = fixture_owner("dev.worlt.argusnexus.test.fixture-2");
        let first_dir = create_owned_history(&root, &first);
        let original = directory_contents(&first_dir);
        let second_default = root.join("second");
        let second_dir = with_test_owner(Some(second.clone()), || {
            super::super::directory::prepare_directory(&second_default, None).unwrap()
        });

        with_test_owner(Some(second), || {
            assert!(
                super::super::directory::prepare_directory(&second_default, Some(&first_dir))
                    .is_err()
            );
            assert!(
                super::super::directory::select_directory(
                    &second_dir,
                    &second_default,
                    Some(&first_dir)
                )
                .is_err()
            );

            let saved = std::cell::Cell::new(false);
            assert!(
                super::super::move_records(&first_dir, &second_dir, || {
                    saved.set(true);
                    Ok(())
                })
                .is_err()
            );
            assert!(!saved.get());
            assert!(super::super::clear(&first_dir).is_err());
            assert!(
                super::super::maintenance::maintain_at(
                    &first_dir,
                    super::super::HistoryOptions::default(),
                    0,
                    0,
                    || false
                )
                .is_err()
            );

            let mut recorder = super::super::HistoryRecorder::start(first_dir.clone());
            recorder.record(&crate::history::tests::snapshot(
                crate::history::maintenance::today() * crate::history::DAY_MS + 2000,
                9.0,
                Vec::new(),
            ));
        });

        assert_eq!(directory_contents(&first_dir), original);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn active_history_writer_rejects_hard_linked_day_files() {
        let root = temp_root("day-hardlink");
        let owner = fixture_owner("dev.worlt.argusnexus");
        let dir = create_owned_history(&root, &owner);
        let day_file = fs::read_dir(&dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .find(|path| {
                path.extension()
                    .is_some_and(|extension| extension == "hist")
            })
            .unwrap();
        let external = root.join("argus-history-sentinel.hist");
        let before = fs::read(&day_file).unwrap();
        fs::hard_link(&day_file, &external).unwrap();

        with_test_owner(Some(owner), || {
            let mut recorder = super::super::HistoryRecorder::start(dir.clone());
            recorder.record(&crate::history::tests::snapshot(
                crate::history::maintenance::today() * crate::history::DAY_MS + 4000,
                9.0,
                Vec::new(),
            ));
        });

        assert_eq!(fs::read(&day_file).unwrap(), before);
        assert_eq!(fs::read(&external).unwrap(), before);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn nexus_refuses_legacy_unknown_and_newer_layout_directories() {
        let root = temp_root("unknown-directories");
        let legacy = root.join("argus");
        with_test_owner(None, || {
            super::super::directory::prepare_directory(&legacy, None).unwrap();
            fs::write(legacy.join("2026-01-01.hist"), b"ARGH\x03original").unwrap();
        });
        let legacy_before = directory_contents(&legacy);
        let owner = fixture_owner("dev.worlt.argusnexus");

        with_test_owner(Some(owner.clone()), || {
            assert!(
                super::super::directory::prepare_directory(
                    &root.join("nexus-default"),
                    Some(&legacy)
                )
                .is_err()
            );
            assert!(!legacy.join("Argus Nexus History").exists());

            let unknown = root.join("unknown");
            fs::create_dir(&unknown).unwrap();
            fs::write(unknown.join(super::super::directory::MARKER), []).unwrap();
            fs::write(unknown.join("note"), b"preserve").unwrap();
            let before = directory_contents(&unknown);
            assert!(
                super::super::directory::prepare_directory(
                    &root.join("nexus-default"),
                    Some(&unknown)
                )
                .is_err()
            );
            assert_eq!(directory_contents(&unknown), before);

            let newer = root.join("newer-layout");
            fs::create_dir(&newer).unwrap();
            fs::write(newer.join(super::super::directory::MARKER), []).unwrap();
            fs::write(
                newer.join(OWNER_FILE),
                br#"{"productId":"dev.worlt.argusnexus","instanceId":"dev.worlt.argusnexus","purpose":"active-history","layoutVersion":2}"#,
            )
            .unwrap();
            fs::write(newer.join("2026-01-01.hist"), b"ARGH\x03sentinel").unwrap();
            let before = directory_contents(&newer);
            assert!(
                super::super::directory::prepare_directory(
                    &root.join("nexus-default"),
                    Some(&newer)
                )
                .is_err()
            );
            assert_eq!(directory_contents(&newer), before);
        });

        assert_eq!(directory_contents(&legacy), legacy_before);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn upstream_history_mode_keeps_nexus_owner_metadata_opaque() {
        let root = temp_root("upstream-owner-compatibility");
        let owner = fixture_owner("dev.worlt.argusnexus");
        let dir = with_test_owner(Some(owner.clone()), || {
            super::super::directory::prepare_directory(&root.join("history"), None).unwrap()
        });
        let owner_path = dir.join(OWNER_FILE);
        let owner_before = fs::read(&owner_path).unwrap();

        with_test_owner(None, || {
            assert_eq!(
                super::super::directory::prepare_directory(&dir, None).unwrap(),
                dir
            );
            super::super::directory::validate_directory(&root.join("current"), &dir).unwrap();

            let mut recorder = super::super::HistoryRecorder::start(dir.clone());
            recorder.record(&crate::history::tests::snapshot(
                crate::history::maintenance::today() * crate::history::DAY_MS + 3000,
                5.0,
                Vec::new(),
            ));
        });

        assert_eq!(fs::read(owner_path).unwrap(), owner_before);
        assert!(fs::read_dir(&dir).unwrap().any(|entry| {
            entry
                .unwrap()
                .path()
                .extension()
                .is_some_and(|extension| extension == "hist")
        }));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn nonempty_custom_parent_gets_an_owned_child_without_changing_sentinels() {
        let root = temp_root("custom-parent");
        let parent = root.join("shared-parent");
        fs::create_dir(&parent).unwrap();
        fs::write(parent.join("notes.txt"), b"keep").unwrap();
        let owner = fixture_owner("dev.worlt.argusnexus");
        let actual = with_test_owner(Some(owner.clone()), || {
            super::super::directory::prepare_directory(&root.join("default"), Some(&parent))
                .unwrap()
        });
        assert_eq!(actual, parent.join("Argus Nexus History"));
        assert_eq!(fs::read(parent.join("notes.txt")).unwrap(), b"keep");
        let record: OwnerRecord =
            serde_json::from_slice(&fs::read(actual.join(OWNER_FILE)).unwrap()).unwrap();
        assert_eq!(record.product_id, owner.product_id());
        assert_eq!(record.instance_id, owner.instance_id());
        assert_eq!(record.purpose, PURPOSE);
        assert!(actual.join(super::super::directory::MARKER).is_file());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn active_history_selection_rejects_parent_and_child_paths_before_creation() {
        let root = temp_root("parent-child");
        let owner = fixture_owner("dev.worlt.argusnexus");
        let current = create_owned_history(&root, &owner);
        let before = directory_contents(&current);
        let default = root.join("default-history");
        let child = current.join("nested-history");

        with_test_owner(Some(owner.clone()), || {
            assert!(
                super::super::directory::select_directory(&current, &default, Some(&child))
                    .is_err()
            );
            assert!(!child.exists());
            assert!(
                super::super::directory::select_directory(&current, &default, Some(&root)).is_err()
            );
        });

        assert_eq!(directory_contents(&current), before);
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn active_history_selection_rejects_reparse_aliases_without_changing_data() {
        let root = temp_root("reparse-alias");
        let owner = fixture_owner("dev.worlt.argusnexus");
        let current = create_owned_history(&root, &owner);
        let alias = root.join("history-alias");
        std::os::windows::fs::symlink_dir(&current, &alias).unwrap();
        let before = directory_contents(&current);
        let default = root.join("default-history");
        let aliased_destination = alias.join("nested-history");

        with_test_owner(Some(owner.clone()), || {
            assert!(
                super::super::directory::select_directory(
                    &current,
                    &default,
                    Some(&aliased_destination)
                )
                .is_err()
            );
        });

        assert_eq!(directory_contents(&current), before);
        assert!(!current.join("nested-history").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn concurrent_instances_cannot_claim_the_same_empty_directory() {
        let root = temp_root("claim-race");
        let dir = root.join("history");
        let first = fixture_owner("dev.worlt.argusnexus");
        let second = fixture_owner("dev.worlt.argusnexus.test.race-2");
        let start = std::sync::Arc::new(std::sync::Barrier::new(3));
        let threads = [first, second].map(|owner| {
            let dir = dir.clone();
            let start = start.clone();
            std::thread::spawn(move || {
                start.wait();
                super::super::directory::prepare_directory_for(&dir, None, Some(&owner))
            })
        });
        start.wait();
        let results = threads.map(|thread| thread.join().unwrap());
        assert_eq!(results.iter().filter(|result| result.is_ok()).count(), 1);
        let record: OwnerRecord =
            serde_json::from_slice(&fs::read(dir.join(OWNER_FILE)).unwrap()).unwrap();
        assert!(
            record.instance_id == "dev.worlt.argusnexus"
                || record.instance_id == "dev.worlt.argusnexus.test.race-2"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn owner_pins_block_owner_replacement_and_directory_rename() {
        let root = temp_root("pinned-directory");
        let owner = fixture_owner("dev.worlt.argusnexus");
        let dir = with_test_owner(Some(owner.clone()), || {
            super::super::directory::prepare_directory(&root.join("history"), None).unwrap()
        });
        let guard = with_test_owner(Some(owner), || {
            super::super::directory::owned_directory(&dir).unwrap()
        });
        assert!(fs::remove_file(dir.join(OWNER_FILE)).is_err());
        assert!(fs::rename(&dir, root.join("renamed")).is_err());
        drop(guard);
        fs::remove_dir_all(root).unwrap();
    }
}
