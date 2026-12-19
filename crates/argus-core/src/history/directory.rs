use super::*;

pub(super) const MARKER: &str = ".argus-history";

pub(crate) struct OwnedDirectory {
    _marker: fs::File,
    _owner: Option<fs::File>,
    _directory: Option<fs::File>,
}

#[cfg(windows)]
impl std::os::windows::io::AsRawHandle for OwnedDirectory {
    fn as_raw_handle(&self) -> std::os::windows::io::RawHandle {
        self._marker.as_raw_handle()
    }
}

/// Keep the marker pinned against removal while opening destructive writers.
pub(crate) fn owned_directory(dir: &Path) -> io::Result<OwnedDirectory> {
    owned_directory_for_current_owner(dir, false)
}

#[cfg(windows)]
pub(super) fn pin_marker(dir: &Path, exclusive: bool) -> io::Result<fs::File> {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    use windows::Win32::Storage::FileSystem::{
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT,
    };
    let marker = OpenOptions::new()
        .read(true)
        .share_mode(if exclusive { 0 } else { 1 })
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT.0)
        .open(dir.join(MARKER))?;
    let meta = marker.metadata()?;
    if !meta.is_file() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
        return Err(invalid());
    }
    Ok(marker)
}

#[cfg(not(windows))]
pub(super) fn pin_marker(dir: &Path, _exclusive: bool) -> io::Result<fs::File> {
    let path = dir.join(MARKER);
    let symlink_meta = fs::symlink_metadata(&path)?;
    if !symlink_meta.file_type().is_file() {
        return Err(invalid());
    }
    let marker = OpenOptions::new().read(true).open(&path)?;
    let meta = marker.metadata()?;
    if !meta.is_file() {
        return Err(invalid());
    }
    Ok(marker)
}

pub(super) fn mark(dir: &Path) -> io::Result<()> {
    match fs::File::create_new(dir.join(MARKER)) {
        Ok(file) => file.sync_all(),
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => pin_marker(dir, false).map(drop),
        Err(e) => Err(e),
    }
}

/// A nonempty custom folder keeps its other files outside Argus storage.
pub fn prepare_directory(default: &Path, selected: Option<&Path>) -> io::Result<PathBuf> {
    let owner = ownership::active_owner();
    prepare_directory_for(default, selected, owner.as_ref())
}

pub(super) fn prepare_directory_for(
    default: &Path,
    selected: Option<&Path>,
    owner: Option<&NexusHistoryOwner>,
) -> io::Result<PathBuf> {
    let actual = match owner {
        Some(owner) => choose_nexus_directory(default, selected, owner)?,
        None => choose_directory(default, selected)?,
    };
    migration::recover_for(&actual, owner)?;
    Ok(actual)
}

fn choose_directory(default: &Path, selected: Option<&Path>) -> io::Result<PathBuf> {
    let dir = selected.unwrap_or(default);
    if !dir.is_absolute() {
        return Err(invalid());
    }
    fs::create_dir_all(dir)?;
    if dir == default {
        mark(dir)?;
        return Ok(dir.into());
    }
    if marked(dir)? {
        return Ok(dir.into());
    }
    let actual = if fs::read_dir(dir)?.next().transpose()?.is_none() {
        dir.into()
    } else {
        let child = dir.join("Argus History");
        match fs::create_dir(&child) {
            Ok(()) => (),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                if !fs::symlink_metadata(&child)?.file_type().is_dir() {
                    return Err(invalid());
                }
                if marked(&child)? {
                    return Ok(child);
                }
                if fs::read_dir(&child)?.next().transpose()?.is_some() {
                    return Err(invalid());
                }
            }
            Err(e) => return Err(e),
        }
        child
    };
    mark(&actual)?;
    Ok(actual)
}

fn choose_nexus_directory(
    default: &Path,
    selected: Option<&Path>,
    owner: &NexusHistoryOwner,
) -> io::Result<PathBuf> {
    let requested = selected.unwrap_or(default);
    ensure_nexus_directory(requested)?;
    if directory_has_identity(requested)? {
        owned_directory_for_owner(requested, Some(owner), false)?;
        return Ok(requested.to_path_buf());
    }
    if directory_is_empty(requested)? {
        claim_nexus_directory(requested, owner)?;
        return Ok(requested.to_path_buf());
    }
    if selected.is_none() {
        return Err(invalid());
    }

    let child = requested.join("Argus Nexus History");
    ownership::validate_path_components(&child)?;
    match fs::symlink_metadata(&child) {
        Ok(metadata) if !metadata.is_dir() => return Err(invalid()),
        Ok(_) => (),
        Err(error) if error.kind() == io::ErrorKind::NotFound => fs::create_dir(&child)?,
        Err(error) => return Err(error),
    }
    if directory_has_identity(&child)? {
        owned_directory_for_owner(&child, Some(owner), false)?;
    } else if directory_is_empty(&child)? {
        claim_nexus_directory(&child, owner)?;
    } else {
        return Err(invalid());
    }
    Ok(child)
}

fn ensure_nexus_directory(dir: &Path) -> io::Result<()> {
    if !dir.is_absolute() {
        return Err(invalid());
    }
    ownership::validate_path_components(dir)?;
    fs::create_dir_all(dir)?;
    ownership::validate_path_components(dir)
}

fn directory_has_identity(dir: &Path) -> io::Result<bool> {
    if ownership::has_record(dir)? {
        return Ok(true);
    }
    match fs::symlink_metadata(dir.join(MARKER)) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

fn directory_is_empty(dir: &Path) -> io::Result<bool> {
    Ok(fs::read_dir(dir)?.next().transpose()?.is_none())
}

fn claim_nexus_directory(dir: &Path, owner: &NexusHistoryOwner) -> io::Result<()> {
    let _directory = ownership::pin_directory(dir, true)?;
    if !directory_is_empty(dir)? {
        return Err(invalid());
    }
    let marker = create_marker(dir)?;
    let owner_file = match ownership::claim(dir, owner) {
        Ok(file) => file,
        Err(error) => {
            drop(marker);
            let _ = fs::remove_file(dir.join(MARKER));
            return Err(error);
        }
    };
    drop(owner_file);
    drop(marker);
    drop(_directory);
    owned_directory_for_owner(dir, Some(owner), false).map(drop)
}

fn create_marker(dir: &Path) -> io::Result<fs::File> {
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
    let file = options.open(dir.join(MARKER))?;
    if let Err(error) = file.sync_all() {
        drop(file);
        let _ = fs::remove_file(dir.join(MARKER));
        return Err(error);
    }
    Ok(file)
}

fn marked(dir: &Path) -> io::Result<bool> {
    match pin_marker(dir, false) {
        Ok(_) => Ok(true),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(e),
    }
}

pub fn select_directory(
    current: &Path,
    default: &Path,
    selected: Option<&Path>,
) -> io::Result<PathBuf> {
    let owner = ownership::active_owner();
    select_directory_for(current, default, selected, owner.as_ref())
}

fn select_directory_for(
    current: &Path,
    default: &Path,
    selected: Option<&Path>,
    owner: Option<&NexusHistoryOwner>,
) -> io::Result<PathBuf> {
    distinct_for(current, selected.unwrap_or(default), owner)?;
    let actual = prepare_directory_for(default, selected, owner)?;
    validate_directory_for(current, &actual, owner)?;
    Ok(actual)
}

// Resolve existing junctions even when the destination itself does not exist.
fn resolved(path: &Path) -> io::Result<PathBuf> {
    if !path.is_absolute() {
        return Err(invalid());
    }
    let absolute = std::path::absolute(path)?;
    let mut missing = Vec::new();
    let mut base = absolute.as_path();
    let mut real = loop {
        match base.canonicalize() {
            Ok(real) => break real,
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                missing.push(base.file_name().ok_or_else(invalid)?);
                base = base.parent().ok_or_else(invalid)?;
            }
            Err(e) => return Err(e),
        }
    };
    for part in missing.iter().rev() {
        real.push(part);
    }
    Ok(real)
}
fn distinct(current: &Path, destination: &Path) -> io::Result<()> {
    let resolve = |p: &Path| -> io::Result<PathBuf> {
        Ok(PathBuf::from(
            resolved(p)?.to_str().ok_or_else(invalid)?.to_lowercase(),
        ))
    };
    let a = resolve(current)?;
    let b = resolve(destination)?;
    if a.starts_with(&b) || b.starts_with(&a) {
        return Err(invalid());
    }
    Ok(())
}

fn probe_suffix() -> io::Result<String> {
    #[cfg(windows)]
    {
        let id =
            unsafe { windows::Win32::System::Com::CoCreateGuid() }.map_err(io::Error::other)?;
        Ok(format!("{id:?}"))
    }
    #[cfg(not(windows))]
    {
        Ok(format!("{}-{}", std::process::id(), unix_ms()))
    }
}

pub fn validate_directory(current: &Path, destination: &Path) -> io::Result<()> {
    let owner = ownership::active_owner();
    validate_directory_for(current, destination, owner.as_ref())
}

fn validate_directory_for(
    current: &Path,
    destination: &Path,
    owner: Option<&NexusHistoryOwner>,
) -> io::Result<()> {
    distinct_for(current, destination, owner)?;
    let _owner = owned_directory_for_owner(destination, owner, false)?;
    let id = probe_suffix()?;
    let probe = destination.join(format!(".argus-write-{id}"));
    let mut file = fs::File::create_new(&probe)?;
    let result = file.write_all(b"Argus").and_then(|()| file.sync_all());
    drop(file);
    let cleanup = fs::remove_file(probe);
    result.and(cleanup)
}

pub(super) fn owned_directory_for_owner(
    dir: &Path,
    owner: Option<&NexusHistoryOwner>,
    exclusive: bool,
) -> io::Result<OwnedDirectory> {
    owned_directory_with_policy(dir, owner, exclusive, false)
}

pub(super) fn owned_directory_for_recovery(
    dir: &Path,
    owner: Option<&NexusHistoryOwner>,
) -> io::Result<OwnedDirectory> {
    owned_directory_with_policy(dir, owner, true, true)
}

fn owned_directory_with_policy(
    dir: &Path,
    owner: Option<&NexusHistoryOwner>,
    exclusive: bool,
    allow_publish: bool,
) -> io::Result<OwnedDirectory> {
    let directory = match owner {
        Some(_) => Some(ownership::pin_directory(dir, exclusive)?),
        None => None,
    };
    let owner_file = match owner {
        Some(expected) => Some(ownership::pin(dir, expected, exclusive)?),
        None => None,
    };
    let marker = pin_marker(dir, exclusive)?;
    if owner.is_some() {
        ownership::validate_regular_file(&marker)?;
    }
    if !allow_publish && dir.join(migration::PUBLISH).try_exists()? {
        return Err(invalid());
    }
    Ok(OwnedDirectory {
        _marker: marker,
        _owner: owner_file,
        _directory: directory,
    })
}

pub(super) fn owned_directory_for_current_owner(
    dir: &Path,
    exclusive: bool,
) -> io::Result<OwnedDirectory> {
    let owner = ownership::active_owner();
    owned_directory_for_owner(dir, owner.as_ref(), exclusive)
}

fn distinct_for(
    current: &Path,
    destination: &Path,
    owner: Option<&NexusHistoryOwner>,
) -> io::Result<()> {
    if owner.is_some() {
        ownership::validate_path_components(current)?;
        ownership::validate_path_components(destination)?;
    }
    distinct(current, destination)
}
