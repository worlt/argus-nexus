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
impl Record {
    fn for_account(self, sid: &str) -> Vec<Grant> {
        if self.sid == sid {
            self.volumes
        } else {
            Vec::new()
        }
    }
    fn change(&mut self, target: &Grant, add: bool) -> Result<()> {
        self.volumes.retain(|v| v.volume != target.volume);
        if add {
            if self.volumes.len() >= 128 {
                return Err(8);
            }
            self.volumes.push(target.clone());
        }
        Ok(())
    }
}
fn directory(sid: &str) -> Result<(PathBuf, Vec<Handle>)> {
    let dir = layout::root()?;
    let mut pin = layout::protect_root_ancestors()?;
    pin.push(security::protect_present(&dir, &dir)?);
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
    Ok(data.for_account(sid))
}
pub(super) fn update(sid: &str, target: &Grant, add: bool) -> Result<()> {
    let (dir, _pin) = directory(sid)?;
    let _lock = layout::management_lock(&dir)?;
    // A crashed writer leaves only an uncommitted protected staging file.
    let stage = dir.join("space-grants.new");
    match security::protect_present(&stage, &dir) {
        Ok(pin) => {
            drop(pin);
            fs::remove_file(&stage).map_err(io)?;
        }
        Err(2 | 3) => (),
        Err(e) => return Err(e),
    }
    let mut file = layout::new_protected_file(&stage)?;
    let result = (|| {
        let mut record = Record {
            sid: sid.into(),
            volumes: read(sid)?,
        };
        record.change(target, add)?;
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

#[test]
fn account_and_volume_identity_survive_letter_changes_only() {
    let mut r = Record {
        sid: "owner".into(),
        volumes: vec![],
    };
    let mut grant = Grant {
        letter: 'C',
        volume: Volume {
            guid: "volume-a".into(),
            serial: 7,
        },
    };
    r.change(&grant, true).unwrap();
    grant.letter = 'D';
    r.change(&grant, true).unwrap();
    assert_eq!(r.volumes, std::slice::from_ref(&grant));
    let encoded = serde_json::to_vec(&r).unwrap();
    let read = |sid: &str| {
        serde_json::from_slice::<Record>(&encoded)
            .unwrap()
            .for_account(sid)
    };
    assert!(read("different").is_empty());
    assert_eq!(read("owner").len(), 1);
    grant.volume.serial += 1;
    r.change(&grant, false).unwrap();
    assert_eq!(r.volumes.len(), 1);
    grant.volume.serial -= 1;
    grant.volume.guid = "volume-b".into();
    r.change(&grant, false).unwrap();
    assert_eq!(r.volumes.len(), 1);
    grant.volume.guid = "volume-a".into();
    r.change(&grant, false).unwrap();
    assert!(r.volumes.is_empty());
}
