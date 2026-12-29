// Windows side of the isolated trial. Never accept a path or drive from the CLI.
#[cfg(test)]
use super::{
    super::{Counts, Item},
    scan,
};
use super::{
    super::{Drive, Volume, code},
    BAD, Geometry, Result,
    device::{Control, Device},
    require,
};
use std::{
    fs::{File, OpenOptions},
    io::{Read, Seek, SeekFrom},
    os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
};
use windows::Win32::{
    Foundation::HANDLE,
    Storage::FileSystem::{
        FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, GetVolumeInformationByHandleW,
    },
    System::{
        IO::DeviceIoControl,
        Ioctl::{
            FSCTL_GET_NTFS_VOLUME_DATA, IOCTL_STORAGE_GET_DEVICE_NUMBER, NTFS_VOLUME_DATA_BUFFER,
            STORAGE_DEVICE_NUMBER,
        },
    },
};

#[derive(PartialEq, Eq)]
struct Target {
    volume: Volume,
    letter: char,
    disk: u32,
    partition: u32,
}

// This must be backed by the independent, live supervisor. Each attestation
// covers permission, disposable VM, owned VHDX mapping and event-source lease.
// A drive selector, marker file or environment flag is not an attestation.
trait Session: Sync {
    fn attest(&self) -> Result<Target>;
    fn stop(&self, code: u32);
}

#[cfg(test)]
fn supervised(
    session: &impl Session,
    deliver: impl FnMut(Vec<Item>) -> Result<()>,
) -> Result<(Counts, usize)> {
    guarded(session, |target, control| {
        let width = std::thread::available_parallelism().map_or(1, usize::from);
        scan::scan(
            control,
            || VolumeReader::open(target),
            width,
            2 << 20,
            deliver,
        )
    })
}

fn guarded<T>(
    session: &impl Session,
    run: impl FnOnce(&Target, &Control) -> Result<T>,
) -> Result<T> {
    // The binding may already have disappeared between the worker's
    // startup handshake and this first check, before Control exists.
    let target = session.attest().inspect_err(|&code| session.stop(code))?;
    if !('R'..='Z').contains(&target.letter)
        || target.disk == 0
        || target.partition == 0
        || std::env::var("SystemDrive").map_or(true, |drive| {
            drive.eq_ignore_ascii_case(&format!("{}:", target.letter))
        })
    {
        session.stop(5);
        return Err(5);
    }
    let guard = || {
        if session.attest()? != target {
            return Err(1167);
        }
        Ok(())
    };
    let control = Control {
        error: 0.into(),
        guard: &guard,
        notify: &|code| session.stop(code),
    };
    control.check()?;
    let result = run(&target, &control).map_err(|e| control.stop(e))?;
    control.check()?;
    Ok(result)
}

struct VolumeReader<'a> {
    file: File,
    target: &'a Target,
    scratch: Vec<u8>,
    sector: usize,
}

fn io_error(error: std::io::Error) -> u32 {
    error.raw_os_error().unwrap_or(31) as u32
}

impl Target {
    fn verify(&self) -> Result<()> {
        let drive = Drive::read(self.letter)?;
        if drive.ntfs.as_ref() != Some(&self.volume) || drive.label != "ArgusSpaceTest" {
            return Err(1167);
        }
        Ok(())
    }
}

impl<'a> VolumeReader<'a> {
    fn open(target: &'a Target) -> Result<Self> {
        target.verify()?;
        // A new synchronous file object for every worker, including the
        // bootstrap reader. No handle duplication and no OVERLAPPED flag.
        let file = OpenOptions::new()
            .read(true)
            .share_mode((FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE).0)
            .open(target.volume.guid.trim_end_matches('\\'))
            .map_err(io_error)?;
        Ok(Self {
            file,
            target,
            scratch: Vec::new(),
            sector: 0,
        })
    }
}

fn geometry(data: NTFS_VOLUME_DATA_BUFFER) -> Result<Geometry> {
    let g = Geometry {
        serial: data.VolumeSerialNumber,
        sector: data.BytesPerSector as u64,
        cluster: data.BytesPerCluster as u64,
        clusters: data.TotalClusters as u64,
        start: data.MftStartLcn as u64,
        valid: data.MftValidDataLength as u64,
        record: data.BytesPerFileRecordSegment as u64,
    }
    .validate()?;
    require(
        data.NumberSectors > 0 && g.clusters * (g.cluster / g.sector) <= data.NumberSectors as u64,
    )?;
    Ok(g)
}

impl Device for VolumeReader<'_> {
    fn geometry(&mut self) -> Result<Geometry> {
        self.target.verify()?;
        let handle = HANDLE(self.file.as_raw_handle());
        let mut serial = 0;
        unsafe { GetVolumeInformationByHandleW(handle, None, Some(&mut serial), None, None, None) }
            .map_err(code)?;
        if serial != self.target.volume.serial {
            return Err(1167);
        }
        let mut device = STORAGE_DEVICE_NUMBER::default();
        let mut data = NTFS_VOLUME_DATA_BUFFER::default();
        let mut used = 0;
        // Only the two fixed, plain output structures are accepted here.
        for (ctl, ptr, len) in [
            (
                IOCTL_STORAGE_GET_DEVICE_NUMBER,
                std::ptr::from_mut(&mut device).cast(),
                size_of_val(&device),
            ),
            (
                FSCTL_GET_NTFS_VOLUME_DATA,
                std::ptr::from_mut(&mut data).cast(),
                size_of_val(&data),
            ),
        ] {
            unsafe {
                DeviceIoControl(
                    handle,
                    ctl,
                    None,
                    0,
                    Some(ptr),
                    len as u32,
                    Some(&mut used),
                    None,
                )
            }
            .map_err(code)?;
            require(used as usize == len)?;
            if ctl == IOCTL_STORAGE_GET_DEVICE_NUMBER
                && (device.DeviceNumber != self.target.disk
                    || device.PartitionNumber != self.target.partition)
            {
                return Err(1167);
            }
        }
        let g = geometry(data)?;
        self.sector = g.sector as usize;
        Ok(g)
    }
    fn read_at(&mut self, pos: u64, out: &mut [u8]) -> Result<usize> {
        let file = &mut self.file;
        aligned(&mut self.scratch, self.sector, pos, out, |start, dst| {
            require(file.seek(SeekFrom::Start(start)).map_err(io_error)? == start)?;
            file.read(dst).map_err(io_error)
        })
    }
}

// A volume can impose sector I/O even when opened without NO_BUFFERING.
// Re-align the next request after a short read. Never expose padding.
fn aligned(
    scratch: &mut Vec<u8>,
    sector: usize,
    pos: u64,
    out: &mut [u8],
    read: impl FnOnce(u64, &mut [u8]) -> Result<usize>,
) -> Result<usize> {
    require(matches!(sector, 512 | 1024 | 2048 | 4096) && !out.is_empty())?;
    let skip = (pos % sector as u64) as usize;
    let len = (out.len() + skip).next_multiple_of(sector);
    scratch.resize(len + 4095, 0);
    let pad = scratch.as_ptr().align_offset(4096);
    let buf = scratch
        .get_mut(pad..)
        .and_then(|s| s.get_mut(..len))
        .ok_or(BAD)?;
    let got = read(pos - skip as u64, buf)?;
    require(got <= len)?;
    if got <= skip {
        return Err(38);
    }
    let n = out.len().min(got - skip);
    out[..n].copy_from_slice(&buf[skip..skip + n]);
    Ok(n)
}

#[test]
fn no_monitor_means_no_open_or_scan() {
    struct Unavailable(std::sync::atomic::AtomicU32);
    impl Session for Unavailable {
        fn attest(&self) -> Result<Target> {
            Err(5)
        }
        fn stop(&self, code: u32) {
            assert_eq!(self.0.swap(code, std::sync::atomic::Ordering::Relaxed), 0);
        }
    }
    let session = Unavailable(0.into());
    assert_eq!(supervised(&session, |_| panic!()).unwrap_err(), 5);
    assert_eq!(session.0.into_inner(), 5);
}

#[test]
fn rebind_during_first_or_final_short_copy_invalidates_the_entire_record() {
    use std::sync::atomic::{AtomicU32, Ordering::SeqCst};

    // Pure memory. The same letter now resolves to another volume even
    // though the opened device still reports its original geometry.
    struct Trial {
        change_at: u32,
        copies: AtomicU32,
        stopped: AtomicU32,
    }
    impl Session for Trial {
        fn attest(&self) -> Result<Target> {
            let changed = self.copies.load(SeqCst) >= self.change_at;
            Ok(Target {
                volume: Volume {
                    guid: if changed { "other" } else { "fixture" }.into(),
                    serial: 912,
                },
                letter: match std::env::var("SystemDrive") {
                    Ok(drive) if drive.eq_ignore_ascii_case("R:") => 'S',
                    _ => 'R',
                },
                disk: 3,
                partition: 1,
            })
        }
        fn stop(&self, code: u32) {
            assert_eq!(self.stopped.swap(code, SeqCst), 0);
        }
    }
    impl Device for &Trial {
        fn geometry(&mut self) -> Result<Geometry> {
            Ok(super::fixture::GEO)
        }
        fn read_at(&mut self, _: u64, dst: &mut [u8]) -> Result<usize> {
            let n = dst.len().min(333);
            dst[..n].fill(1);
            self.copies.fetch_add(1, SeqCst);
            Ok(n)
        }
    }
    for change_at in [1, 4] {
        let trial = Trial {
            change_at,
            copies: 0.into(),
            stopped: 0.into(),
        };
        let result = guarded(&trial, |_, control| {
            let mut reader = super::device::Reader {
                io: &trial,
                geo: super::fixture::GEO,
                control,
            };
            reader.exact(0, &mut [0; 1024])
        });
        assert_eq!(result, Err(1167));
        assert_eq!(trial.copies.into_inner(), change_at);
        assert_eq!(trial.stopped.into_inner(), 1167);
    }
}

#[test]
fn volume_information_and_unaligned_tail_are_bounded() {
    let data = NTFS_VOLUME_DATA_BUFFER {
        VolumeSerialNumber: 912,
        TotalClusters: 224,
        NumberSectors: 224,
        BytesPerSector: 512,
        BytesPerCluster: 512,
        BytesPerFileRecordSegment: 1024,
        MftStartLcn: 100,
        MftValidDataLength: 21 * 1024,
        ..Default::default()
    };
    assert_eq!(geometry(data).unwrap(), super::fixture::GEO);
    assert_eq!(
        geometry(NTFS_VOLUME_DATA_BUFFER {
            MftValidDataLength: -1,
            ..data
        }),
        Err(BAD)
    );
    assert_eq!(
        geometry(NTFS_VOLUME_DATA_BUFFER {
            NumberSectors: 223,
            ..data
        }),
        Err(BAD)
    );
    let mut scratch = Vec::new();
    let mut dst = [0; 1024];
    assert_eq!(
        aligned(&mut scratch, 4096, 7168, &mut dst, |start, buf| {
            assert_eq!(
                (start, buf.len(), buf.as_ptr().align_offset(4096)),
                (4096, 4096, 0)
            );
            buf[3072..].fill(12);
            Ok(3584)
        }),
        Ok(512)
    );
    assert_eq!((&dst[..512], &dst[512..]), (&[12; 512][..], &[0; 512][..]));
    assert_eq!(
        aligned(&mut scratch, 4096, 7680, &mut dst[512..], |_, _| Ok(3584)),
        Err(38)
    );
    assert_eq!(
        aligned(&mut scratch, 512, 0, &mut dst, |_, _| Ok(1025)),
        Err(BAD)
    );
}
