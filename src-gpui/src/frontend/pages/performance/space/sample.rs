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
        for (k, ext) in ["zip", "mp4", "iso", "bin", "txt"].iter().enumerate() {
            let bytes = ((*size as u64) << 30) * (5 - k as u64) / 15;
            b.add(Item {
                id: id * 100 + k as u64,
                parent: id,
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
    let count = files.min(600) as usize;
    for i in 0..count {
        let parent = (i % dirs.len()) as u64 + 1;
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
    b.finish(Counts::default(), || Ok(())).unwrap()
}
