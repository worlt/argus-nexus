//! Enumerate directories, never open file data streams or descend into links.
mod prefetch;
use super::*;
use std::{
    fs::{self, OpenOptions},
    os::windows::{
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Component, Path},
};
use windows::Win32::Foundation::HANDLE;
fn io(e: std::io::Error) -> u32 {
    e.raw_os_error().unwrap_or(31) as u32
}
fn local(path: &Path) -> Result<()> {
    let Some(Component::Prefix(p)) = path.components().next() else {
        return Err(87);
    };
    let std::path::Prefix::Disk(letter) = p.kind() else {
        return Err(87);
    };
    if !path.is_absolute() || path.components().any(|c| c == Component::ParentDir) {
        return Err(87);
    }
    Drive::read((letter as char).to_ascii_uppercase())?;
    for part in path.ancestors() {
        let attrs = fs::symlink_metadata(part).map_err(io)?.file_attributes();
        if attrs & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
            return Err(50);
        }
    }
    Ok(())
}
struct Entry {
    name: String,
    raw: u64,
    attrs: u32,
    logical: u64,
    allocated: u64,
}

fn entries(
    path: &Path,
    buffer: &mut [u64],
    mut emit: impl FnMut(Entry) -> Result<()>,
) -> Result<()> {
    let file = OpenOptions::new()
        .access_mode(FILE_LIST_DIRECTORY.0)
        .custom_flags((FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).0)
        .open(path)
        .map_err(io)?;
    if file.metadata().map_err(io)?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
        return Err(50);
    }
    let mut first = true;
    loop {
        let res = unsafe {
            GetFileInformationByHandleEx(
                HANDLE(file.as_raw_handle()),
                FileIdBothDirectoryInfo,
                buffer.as_mut_ptr().cast(),
                size_of_val(buffer) as u32,
            )
        }
        .map_err(code);
        match res {
            Err(18) => return Ok(()),
            // Some file systems cannot supply file IDs in a directory query.
            Err(1 | 50 | 87) if first => {
                for item in fs::read_dir(path).map_err(io)? {
                    let item = item.map_err(io)?;
                    let m = item.metadata().map_err(io)?;
                    emit(Entry {
                        name: item.file_name().into_string().map_err(|_| 1113u32)?,
                        raw: 0,
                        attrs: m.file_attributes(),
                        logical: m.file_size(),
                        allocated: u64::MAX,
                    })?;
                }
                return Ok(());
            }
            other => other?,
        }
        first = false;
        let mut at = 0usize;
        loop {
            let left = size_of_val(buffer) - at;
            if left < size_of::<FILE_ID_BOTH_DIR_INFO>() {
                return Err(13);
            }
            // The variable record is bounded by the directory query buffer.
            let base = unsafe { buffer.as_ptr().cast::<u8>().add(at) };
            let info = unsafe { base.cast::<FILE_ID_BOTH_DIR_INFO>().read_unaligned() };
            let start = std::mem::offset_of!(FILE_ID_BOTH_DIR_INFO, FileName);
            let len = info.FileNameLength as usize;
            if start + len > left || !len.is_multiple_of(2) || !at.is_multiple_of(2) {
                return Err(13);
            }
            let name =
                unsafe { std::slice::from_raw_parts(base.add(start).cast::<u16>(), len / 2) };
            let name = String::from_utf16(name).map_err(|_| 1113u32)?;
            if name != "." && name != ".." {
                emit(Entry {
                    name,
                    raw: info.FileId as u64,
                    attrs: info.FileAttributes,
                    logical: info.EndOfFile.max(0) as u64,
                    allocated: info.AllocationSize.max(0) as u64,
                })?;
            }
            let step = info.NextEntryOffset as usize;
            if step == 0 {
                break;
            }
            if step < start + len || step > left {
                return Err(13);
            }
            at += step;
        }
    }
}
fn recover(node: u32, error: u32, counts: &mut Counts) -> Result<()> {
    if node == 0 || matches!(error, 995 | 21 | 1167 | 1005 | 1117) {
        return Err(error);
    }
    counts.skipped += 1;
    Ok(())
}

pub fn ordinary(
    root: String,
    budget: usize,
    check: impl FnMut(u64) -> Result<()>,
) -> Result<Index> {
    walk(root, budget, check, None)
}
pub fn ordinary_observed(
    root: String,
    budget: usize,
    check: impl FnMut(u64) -> Result<()>,
    mut observe: impl FnMut(&Builder),
) -> Result<Index> {
    walk(root, budget, check, Some(&mut observe))
}
fn walk(
    root: String,
    budget: usize,
    mut check: impl FnMut(u64) -> Result<()>,
    mut observe: Option<&mut dyn FnMut(&Builder)>,
) -> Result<Index> {
    local(Path::new(&root))?;
    let mut b = Builder::new(root, budget);
    if observe.is_some() {
        b.track_progress();
    }
    let mut counts = Counts::default();
    let mut dirs = vec![(0, 0u64)];
    let mut fallback = u64::MAX;
    let mut buffer = vec![0u64; 8192];
    let mut readers = prefetch::Readers::default();
    let mut since_check = 0;
    while let Some((node, parent)) = dirs.pop() {
        check(b.files())?;
        if let Some(observe) = &mut observe {
            observe(&b);
        }
        let pending = dirs.len();
        let path = b.index.path(node);
        let result = readers.visit(node, &path, &mut buffer, |entry| {
            let Some(Entry {
                name,
                raw,
                attrs,
                logical,
                mut allocated,
            }) = entry
            else {
                return check(b.files());
            };
            since_check += 1;
            if since_check == 256 {
                since_check = 0;
                check(b.files())?;
                if let Some(observe) = &mut observe {
                    observe(&b);
                }
            }
            if attrs & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
                counts.skipped += 1;
                return Ok(());
            }
            let dir = attrs & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
            if !dir
                && (allocated == u64::MAX
                    || attrs & (FILE_ATTRIBUTE_COMPRESSED | FILE_ATTRIBUTE_SPARSE_FILE).0 != 0)
            {
                let w = wide(&path.join(&name).to_string_lossy());
                let mut high = 0;
                let low = unsafe { GetCompressedFileSizeW(PCWSTR(w.as_ptr()), Some(&mut high)) };
                if low == u32::MAX && unsafe { windows::Win32::Foundation::GetLastError() }.0 != 0 {
                    counts.skipped += 1;
                    return Ok(());
                }
                allocated = ((high as u64) << 32) | low as u64;
            }
            let id = if raw == 0 {
                fallback -= 1;
                fallback
            } else {
                raw
            };
            let old = b.index.nodes.len();
            if !b.add(Item {
                id,
                parent,
                name,
                dir,
                allocated: if dir { 0 } else { allocated },
                logical: if dir { 0 } else { logical },
            }) {
                return Err(8);
            }
            if dir && b.index.nodes.len() > old {
                dirs.push((old as u32, id))
            }
            Ok(())
        });
        match result {
            Ok(()) => (),
            Err(8) if b.index.counts.limited => break,
            Err(e) => recover(node, e, &mut counts)?,
        }
        readers.schedule(node, &dirs, pending, &b.index);
    }
    drop(readers);
    let files = b.files();
    if let Some(observe) = &mut observe {
        observe(&b);
    }
    b.finish(counts, || check(files))
}

#[test]
fn skip_inaccessible_child_but_stop_on_denied_root_or_removed_volume() {
    let mut counts = Counts::default();
    assert_eq!(recover(0, 5, &mut counts), Err(5));
    assert_eq!(recover(1, 5, &mut counts), Ok(()));
    assert_eq!(recover(2, 2, &mut counts), Ok(()));
    for e in [21, 1005, 1117, 1167, 995] {
        assert_eq!(recover(1, e, &mut counts), Err(e));
    }
    assert_eq!(counts.skipped, 2);
}
