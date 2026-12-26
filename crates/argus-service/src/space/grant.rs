//! The service owner and the per-volume opt-ins are distinct. Old installations
//! have no grants. Only an explicitly confirmed elevated helper writes this file.
use super::*;
use crate::{layout, owner, util::io};
use std::{fs, io::Write, path::PathBuf};
use windows::Win32::Storage::FileSystem::{
    MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH, MoveFileExW,
};
#[derive(Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Record {
    sid: String,
    volumes: Vec<Grant>,
}
fn directory(sid: &str) -> Result<(PathBuf, Handle)> {
    let dir = layout::root()?;
    let pin = security::protect_directory(&dir, &dir)?;
    if owner::owner(&dir)? != sid {
        return Err(5);
    }
    Ok((dir, pin))
}
pub(super) fn read(sid: &str) -> Result<Vec<Grant>> {
    let (dir, _pin) = directory(sid)?;
    let path = dir.join(GRANTS);
    let _file = match security::protect_present(&path, &dir) {
        Ok(pin) => pin,
        Err(2 | 3) => return Ok(vec![]),
        Err(e) => return Err(e),
    };
    if fs::metadata(&path).map_err(io)?.len() > 64 * 1024 {
        return Err(13);
    }
    let data: Record = serde_json::from_slice(&fs::read(path).map_err(io)?).map_err(|_| 13u32)?;
    if data.sid != sid {
        return Ok(vec![]);
    }
    Ok(data.volumes)
}
pub(super) fn update(sid: &str, target: &Grant, add: bool) -> Result<()> {
    let (dir, _pin) = directory(sid)?;
    // Exclusive creation serializes updates. Never truncate a pre-existing file.
    let stage = dir.join("space-grants.new");
    let mut file = layout::new_protected_file(&stage)?;
    let result = (|| {
        let mut volumes = read(sid)?;
        volumes.retain(|v| v.volume != target.volume);
        if add {
            if volumes.len() >= 128 {
                return Err(8);
            }
            volumes.push(target.clone());
        }
        let record = Record {
            sid: sid.into(),
            volumes,
        };
        let bytes = serde_json::to_vec(&record).map_err(|_| 13u32)?;
        file.write_all(&bytes).map_err(io)?;
        file.sync_all().map_err(io)?;
        drop(file);
        let from = wide(&stage.to_string_lossy());
        let to = wide(&dir.join(GRANTS).to_string_lossy());
        unsafe {
            MoveFileExW(
                PCWSTR(from.as_ptr()),
                PCWSTR(to.as_ptr()),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
        }
        .map_err(win)
    })();
    if result.is_err() {
        let _ = fs::remove_file(stage);
    }
    result
}
