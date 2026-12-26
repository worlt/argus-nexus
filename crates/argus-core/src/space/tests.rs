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
    let scan = ordinary(root.to_str().unwrap().into(), 16 << 20, |_| Ok(()));
    std::fs::remove_file(p).unwrap();
    std::fs::remove_file(link).unwrap();
    std::fs::remove_dir(dir).unwrap();
    std::fs::remove_dir(root).unwrap();
    let idx = scan.unwrap();
    assert_eq!(idx.nodes[0].logical, 8192);
    assert_eq!(idx.counts.aliases, 1);
    assert_eq!(idx.files.len(), 1);
}
#[test]
#[ignore = "explicit benchmark"]
fn million() {
    let t = std::time::Instant::now();
    let mut b = Builder::new(String::new(), 1 << 30);
    for id in 1..=1_000_000 {
        assert!(b.add(item(id, 0, false)))
    }
    let idx = b.finish(Counts::default(), || Ok(())).unwrap();
    assert_eq!(idx.file_count, 1_000_000);
    assert_eq!(idx.nodes[0].allocated, 4_096_000_000);
    eprintln!(
        "index time {:?}, retained nodes + names {} bytes",
        t.elapsed(),
        idx.nodes.capacity() * size_of::<Node>() + idx.names.capacity()
    )
}
