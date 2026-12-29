use super::*;
fn item(id: u64, parent: u64, dir: bool) -> Item {
    Item {
        id,
        parent,
        name: format!("{id}.txt"),
        dir,
        allocated: if dir { 0 } else { 4096 },
        logical: if dir { 0 } else { 21 },
    }
}
#[test]
fn reverse_order_aliases_and_orphans() {
    let mut b = Builder::new("demo".into(), 16 << 20);
    for i in [
        item(3, 2, false),
        item(3, 0, false),
        item(2, 0, true),
        item(4, 5, true),
        item(5, 4, true),
        item(7, 8, false),
    ] {
        assert!(b.add(i))
    }
    let idx = b.finish(Counts::default(), || Ok(())).unwrap();
    assert_eq!(idx.nodes[0].allocated, 4096);
    assert_eq!(idx.counts.aliases, 1);
    assert_eq!(idx.files.len(), 1);
    assert_eq!(idx.types[0].2, 21);
    assert_eq!(idx.children(0).len(), 1);
    assert_eq!(idx.children(idx.children(0)[0]), idx.files);
    assert_eq!(idx.counts.skipped, 4);
    assert_eq!(
        idx.path(idx.files[0]),
        PathBuf::from("demo").join("2.txt").join("3.txt")
    );
}
#[test]
fn cap_and_cancel() {
    let mut b = Builder::new(String::new(), (4 << 20) + 256);
    assert!(b.add(item(1, 0, false)));
    assert!(!b.add(item(2, 0, false)));
    let idx = b.finish(Counts::default(), || Ok(())).unwrap();
    assert!(idx.counts.limited);
    assert_eq!(idx.files.len(), 1);
    assert!(
        Builder::new(String::new(), 0)
            .finish(Counts::default(), || Err(995))
            .is_err()
    )
}
#[test]
fn exact_budget_includes_a_late_parent_only_once() {
    // Three names at 26 bytes each, plus three node reservations.
    let budget = (4 << 20) + 3 * (192 + 26);
    for remaining in [budget - 1, budget] {
        let mut b = Builder::new(String::new(), remaining);
        assert!(b.add(item(2, 1, false)));
        assert!(b.add(item(3, 1, false)));
        assert_eq!(b.add(item(1, 0, true)), remaining == budget);
        assert_eq!(b.index.counts.limited, remaining < budget);
        assert_eq!(b.ids.len(), 3);
        assert_eq!(b.remaining, if remaining == budget { 0 } else { 25 });
    }
}

#[test]
fn sibling_scans_preserve_hard_link_order_limits_and_cancellation() {
    let root = std::env::temp_dir().join(format!("agn-siblings-{}", std::process::id()));
    let path = root.to_str().unwrap();
    let folder = |i| root.join(format!("folder-{i:02}"));
    std::fs::create_dir(&root).unwrap();
    for i in 0..16 {
        let dir = folder(i);
        std::fs::create_dir(&dir).unwrap();
        std::fs::write(dir.join("local"), [0; 50]).unwrap();
        if i == 0 {
            std::fs::write(dir.join("shared"), [0; 17]).unwrap();
        } else {
            std::fs::hard_link(folder(0).join("shared"), dir.join("shared")).unwrap();
        }
    }
    let complete = ordinary(path.into(), usize::MAX, |_| Ok(()));
    let limited = ordinary(path.into(), (4 << 20) + 24 * 226, |_| Ok(()));
    let cancelled = ordinary(path.into(), usize::MAX, |files| {
        if files >= 6 { Err(995) } else { Ok(()) }
    });
    for i in 0..16 {
        let dir = folder(i);
        std::fs::remove_file(dir.join("shared")).unwrap();
        std::fs::remove_file(dir.join("local")).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
    std::fs::remove_dir(root).unwrap();
    let idx = complete.unwrap();
    assert_eq!(idx.file_count, 17);
    assert_eq!(idx.counts.aliases, 15);
    assert_eq!(idx.counts.skipped, 0);
    assert_eq!(idx.nodes[0].logical, 817);
    // The last directory discovered is always popped first from the stack.
    assert_eq!(idx.nodes[16].logical, 67);
    let partial = limited.unwrap();
    assert!(partial.counts.limited);
    assert!((2..17).contains(&partial.file_count));
    assert_eq!(partial.nodes[16].logical, 67);
    assert!(matches!(cancelled, Err(995)));
}

#[test]
fn temporary_tree() {
    let root = std::env::temp_dir().join(format!(
        "agn-space-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let dir = root.join("sub");
    std::fs::create_dir(&dir).unwrap();
    let p = dir.join("sample.dat");
    std::fs::write(&p, [42; 8192]).unwrap();
    let link = root.join("other");
    std::fs::hard_link(&p, &link).unwrap();
    let third = dir.join("third");
    std::fs::hard_link(&p, &third).unwrap();
    let scan = || ordinary(root.to_str().unwrap().into(), 16 << 20, |_| Ok(()));
    let results = [scan(), scan(), scan()];
    let cancel = ordinary(root.to_str().unwrap().into(), 16 << 20, |_| Err(995));
    std::fs::remove_file(third).unwrap();
    std::fs::remove_file(p).unwrap();
    std::fs::remove_file(link).unwrap();
    std::fs::remove_dir(dir).unwrap();
    std::fs::remove_dir(root).unwrap();
    assert!(matches!(cancel, Err(995)));
    for scan in results {
        let idx = scan.unwrap();
        assert_eq!(idx.nodes[0].logical, 8192);
        assert_eq!(idx.counts.aliases, 2);
        assert_eq!(idx.files.len(), 1);
    }
}

#[test]
fn descending_directory_ranges_and_bounded_top_files() {
    let mut b = Builder::new("demo".into(), 16 << 20);
    assert!(b.add(item(1, 0, true)));
    for id in 2..=2102 {
        let mut entry = item(id, 1, false);
        entry.allocated = id;
        assert!(b.add(entry));
    }
    let idx = b.finish(Counts::default(), || Ok(())).unwrap();
    assert_eq!(idx.children(1).len(), 2101);
    let (detail, groups) = idx.detail(1);
    assert_eq!(detail, &idx.children(1)[..DETAIL_LIMIT]);
    assert_eq!(groups.len(), GROUPS);
    let named = detail
        .iter()
        .map(|&id| idx.nodes[id as usize].allocated)
        .sum::<u64>();
    assert_eq!(named + groups.iter().sum::<u64>(), idx.nodes[1].allocated);
    assert!(groups.is_sorted_by(|a, b| a >= b));
    assert_eq!(idx.children(1)[..1000], idx.files);
    assert!(idx.children(1).windows(2).all(|w| w[0] > w[1]));
    assert!(idx.children(2).is_empty());
}

#[test]
fn extension_totals_fold_case_and_unusable_suffixes() {
    let mut b = Builder::new("demo".into(), 16 << 20);
    for (id, name, allocated, logical) in [
        (1, "upper.TXT", 4_096, 21),
        (2, "lower.txt", 8_192, 31),
        (3, "README", 16_384, 41),
        (4, ".hidden", 32_768, 51),
        (5, "long.abcdefghijklmnopqrstuvwxyz12345678", 65_536, 61),
    ] {
        let mut entry = item(id, 0, false);
        entry.name = name.into();
        entry.allocated = allocated;
        entry.logical = logical;
        assert!(b.add(entry));
    }
    let idx = b.finish(Counts::default(), || Ok(())).unwrap();
    assert_eq!(idx.types.len(), 2);
    assert_eq!(
        idx.types.iter().find(|(name, _, _)| name == "txt"),
        Some(&("txt".into(), 12_288, 52))
    );
    assert_eq!(
        idx.types.iter().find(|(name, _, _)| name.is_empty()),
        Some(&("".into(), 114_688, 153))
    );
}

#[test]
#[ignore = "local directory measurement"]
fn generated_tree() {
    let dir = std::env::temp_dir().join(format!("agn-space-measure-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let folder = |i| dir.join(format!("dir-{i}"));
    let file = |i, j| folder(i).join(format!("demo-{j}.dat"));
    for i in 0..64 {
        std::fs::create_dir(folder(i)).unwrap();
        for j in 0..64 {
            std::fs::write(file(i, j), [42; 1024]).unwrap();
        }
    }
    for _ in 0..3 {
        let start = std::time::Instant::now();
        let index = ordinary(dir.to_str().unwrap().into(), memory_budget(), |_| Ok(())).unwrap();
        eprintln!(
            "4096 files in 64 directories: {:?}, logical={}, allocated={}",
            start.elapsed(),
            index.nodes[0].logical,
            index.nodes[0].allocated
        );
        assert_eq!(index.nodes[0].logical, 4096 * 1024);
    }
    let mut previews = Vec::new();
    let mut next = 512;
    let complete = ordinary_observed(
        dir.to_str().unwrap().into(),
        memory_budget(),
        |_| Ok(()),
        |b| {
            if b.files() >= next {
                let p = b.preview().unwrap();
                previews.push((
                    p.file_count,
                    p.nodes[0].logical,
                    p.nodes[0].allocated,
                    p.children(0).len(),
                ));
                next += 512;
            }
        },
    )
    .unwrap();
    for i in 0..64 {
        for j in 0..64 {
            std::fs::remove_file(file(i, j)).unwrap();
        }
        std::fs::remove_dir(folder(i)).unwrap();
    }
    std::fs::remove_dir(dir).unwrap();
    assert_eq!(previews.len(), 8);
    for (files, logical, _, folders) in &previews {
        assert_eq!(*logical, files * 1024);
        assert_eq!(*folders as u64, files / 64);
    }
    assert_eq!(previews.last().unwrap().2, complete.nodes[0].allocated);
}

#[test]
#[ignore = "explicit benchmark"]
fn million() {
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS_EX};
    let memory = || {
        let mut m = PROCESS_MEMORY_COUNTERS_EX::default();
        unsafe {
            GetProcessMemoryInfo(
                GetCurrentProcess(),
                (&raw mut m).cast(),
                size_of_val(&m) as u32,
            )
            .unwrap()
        };
        (m.PrivateUsage, m.PeakWorkingSetSize)
    };
    let before = memory();
    let t = std::time::Instant::now();
    let mut b = Builder::new(String::new(), 1 << 30);
    for id in 1..=1_000_000 {
        assert!(b.add(item(id, 0, false)))
    }
    let idx = b.finish(Counts::default(), || Ok(())).unwrap();
    let after = memory();
    assert_eq!(idx.file_count, 1_000_000);
    assert_eq!(idx.children(0).len(), 1_000_000);
    assert_eq!(idx.nodes[0].allocated, 4_096_000_000);
    eprintln!(
        "index time {:?}, nodes + names + children {} bytes, private delta {}, process peak WS {}",
        t.elapsed(),
        idx.nodes.capacity() * size_of::<Node>()
            + idx.names.capacity()
            + idx.children.capacity() * 4,
        after.0.saturating_sub(before.0),
        after.1
    )
}

/// Opt-in integration test for a dedicated local NTFS test volume in the lab.
/// Only aggregate timing and counters leave the index.
#[test]
#[ignore = "requires an elevated disposable VM and dedicated test volume"]
fn lab_fast_volume() {
    assert_eq!(
        std::env::var("ARGUS_DISPOSABLE_MACHINE").as_deref(),
        Ok("1")
    );
    assert!(crate::privilege::is_elevated());
    let letter = std::env::var("ARGUS_SPACE_TEST_DRIVE")
        .unwrap()
        .parse::<char>()
        .unwrap();
    assert_ne!(
        std::env::var("SystemDrive").unwrap().to_ascii_uppercase(),
        format!("{letter}:")
    );
    let volume = Drive::read(letter).unwrap().ntfs.unwrap();
    let root = format!("{letter}:\\");
    let sentinel = PathBuf::from(&root).join("agn-space-fixture.bin");
    let expected = std::fs::symlink_metadata(&sentinel).unwrap().len();
    assert!(expected > 0);
    let mut changed = volume.clone();
    changed.serial ^= 1;
    assert!(matches!(
        fast(letter, &changed, || true, |_| panic!()),
        Err(1167)
    ));
    let read = |quick, parallel| {
        use std::hash::{DefaultHasher, Hash, Hasher};
        let start = std::time::Instant::now();
        let idx = if quick {
            let mut b = Builder::new(root.clone(), memory_budget());
            let add = |rows: Vec<Item>| {
                assert!(rows.into_iter().all(|r| b.add(r)));
                Ok(())
            };
            let counts = if parallel {
                let (counts, readers) = fast_parallel(letter, &volume, || true, add).unwrap();
                if PathBuf::from(&root).join("layout-window-test").is_dir() {
                    assert!(
                        readers > 1,
                        "dedicated layout test fell back to a single reader"
                    );
                }
                Ok(counts)
            } else {
                fast(letter, &volume, || true, add)
            }
            .unwrap();
            b.finish(counts, || Ok(())).unwrap()
        } else {
            ordinary(root.clone(), memory_budget(), |_| Ok(())).unwrap()
        };
        eprintln!(
            "quick={quick} parallel={parallel} wall={:?} files={} directories_excluding_root={} logical={} allocated={} skipped={} aliases={} limited={}",
            start.elapsed(),
            idx.file_count,
            idx.nodes.iter().skip(1).filter(|node| node.dir).count(),
            idx.nodes[0].logical,
            idx.nodes[0].allocated,
            idx.counts.skipped,
            idx.counts.aliases,
            idx.counts.limited
        );
        let id = idx
            .children(0)
            .iter()
            .find(|id| idx.name(**id) == "agn-space-fixture.bin")
            .unwrap();
        let item = &idx.nodes[*id as usize];
        assert_eq!(item.logical, expected);
        assert!(!idx.counts.limited);
        let mut digest = DefaultHasher::new();
        for (i, node) in idx.nodes.iter().enumerate() {
            (
                idx.name(i as u32),
                node.parent,
                node.dir,
                node.allocated,
                node.logical,
            )
                .hash(&mut digest);
        }
        (
            item.allocated,
            idx.file_count,
            idx.nodes.len(),
            idx.nodes[0].allocated,
            idx.nodes[0].logical,
            idx.counts.skipped,
            idx.counts.aliases,
            digest.finish(),
        )
    };
    let serial = read(true, false);
    assert_eq!(serial, read(true, true));
    assert_eq!(serial.0, read(false, false).0);
}
