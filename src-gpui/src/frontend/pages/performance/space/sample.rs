//! Isolated UI fixture. No access to the service or file system.
use super::*;
use argus_core::space::{Builder, Counts, Item, Volume};
pub(super) fn drives(letters: Vec<char>) -> Reply {
    Reply::Ready(
        letters
            .into_iter()
            .map(|letter| Drive {
                letter,
                total: 512 << 30,
                free: 121 << 30,
                label: "Contoso".into(),
                ntfs: (letter != 'E').then(|| Volume {
                    guid: format!("demo-{letter}"),
                    serial: 1,
                }),
            })
            .collect(),
        Ok(vec![]),
        true,
    )
}
pub(super) fn report(root: String) -> Reply {
    let mut b = Builder::new(root, 16 << 20);
    for (i, (name, size)) in [
        ("Users", 142),
        ("Program Files", 86),
        ("Media", 56),
        ("Windows", 38),
        ("Games", 26),
        ("Projects", 21),
        ("Backups", 12),
        ("Tools", 6),
        ("Data", 2),
    ]
    .iter()
    .enumerate()
    {
        let id = i as u64 + 1;
        b.add(Item {
            name: name.to_string(),
            id,
            parent: 0,
            dir: true,
            logical: 0,
            allocated: 0,
        });
        let mut parent = id;
        if i == 0 {
            for (k, name) in ["Studio", "Videos", "Recordings"].into_iter().enumerate() {
                let child = 20 + k as u64;
                b.add(Item {
                    id: child,
                    parent,
                    name: name.into(),
                    dir: true,
                    allocated: 0,
                    logical: 0,
                });
                parent = child;
            }
        }
        for (k, ext) in ["zip", "mp4", "iso", "bin", "txt"].iter().enumerate() {
            let bytes = ((*size as u64) << 30) * (5 - k as u64) / 15;
            b.add(Item {
                id: id * 100 + k as u64,
                parent,
                dir: false,
                name: format!("{name}-{k}.{ext}"),
                allocated: bytes,
                logical: bytes,
            });
        }
    }
    let index = b.finish(Counts::default(), || Ok(())).unwrap();
    Reply::Report(Box::new(index), None)
}

pub(super) fn progress(root: String, files: u64) -> argus_core::space::Index {
    let mut b = Builder::new(root, 16 << 20);
    b.track_progress();
    // A fixed, distinctly partial directory tree. The fixture only controls
    // how much of this deterministic tree has arrived, never its byte labels.
    let dirs = [
        "Users",
        "Applications",
        "Media",
        "Projects",
        "Archives",
        "Other",
    ];
    for (i, name) in dirs.into_iter().enumerate() {
        let id = i as u64 + 1;
        b.add(Item {
            id,
            parent: 0,
            name: name.into(),
            dir: true,
            allocated: 0,
            logical: 0,
        });
    }
    for (i, name) in ["Studio", "Libraries", "Clips"].into_iter().enumerate() {
        b.add(Item {
            id: 20 + i as u64,
            parent: 1 + i as u64,
            name: name.into(),
            dir: true,
            allocated: 0,
            logical: 0,
        });
    }
    let count = files.min(4096) as usize;
    for i in 0..count {
        let parent = match i % dirs.len() {
            _ if i == 7 => 0,
            k @ 0..=2 => k as u64 + 20,
            k => k as u64 + 1,
        };
        let id = i as u64 + 100;
        let bytes = 4096u64 << (i % 13);
        b.add(Item {
            id,
            parent,
            name: format!("item-{i:04}.dat"),
            dir: false,
            allocated: bytes,
            logical: bytes.saturating_sub(257),
        });
    }
    b.preview().unwrap()
}
