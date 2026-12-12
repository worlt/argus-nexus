//! Synthetic writer evidence only: no collector, GUI, service or user data.
use argus_app::{config, nexus_history, nexus_identity};
use argus_core::{collector::Snapshot, hardware::Hardware, history, system::SystemStats};
use std::{fs, path::Path};

#[test]
#[ignore = "explicit scratch root required; run separately from other tests"]
fn g6_synthetic_history_writer_evidence() {
    let root = std::env::var_os("ARGUS_TEST_DATA_ROOT").expect("explicit scratch root required");
    let root = Path::new(&root);
    assert!(root.is_absolute());
    assert!(root.is_dir() && fs::read_dir(root).unwrap().next().is_none());
    let mut component = std::path::PathBuf::new();
    for part in root.components() {
        component.push(part);
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            assert_eq!(
                fs::symlink_metadata(&component).unwrap().file_attributes() & 0x400,
                0
            );
        }
        assert!(
            !fs::symlink_metadata(&component)
                .unwrap()
                .file_type()
                .is_symlink()
        );
    }
    assert_eq!(config::distribution(), config::Distribution::Unconfigured);
    let id = format!("{}.test.g6-writer", config::identifier());
    assert!(config::test_identifier_is_valid(&id));
    let dir = root.join("LOCALAPPDATA").join(&id).join("history");
    nexus_history::configure_owner(&id).unwrap();
    history::prepare_directory(&dir, None).unwrap();
    let base = 1_767_225_600_000i64;
    let mut recorder = history::HistoryRecorder::new(dir.clone());
    for offset in [0, 1000, 5000, 6000] {
        recorder.record(&Snapshot {
            seq: offset as u64,
            timestamp: base + offset,
            system: SystemStats {
                cpu: 12.5,
                mem_used: 8 << 30,
                mem_total: 16 << 30,
                ..Default::default()
            },
            hardware: Hardware::default(),
            processes: Vec::new(),
            sessions: Vec::new(),
            leaks: Vec::new(),
            process_network: false,
        });
    }
    recorder.stop(false);
    drop(recorder);
    let range = history::range(&dir).expect("synthetic frames must be readable from disk");
    assert_eq!(range.0, base);
    assert!(range.1 >= base + 5000);
    assert!(history::frame(&dir, base).is_some());
    let owner_file = dir.join(history::NEXUS_OWNER_FILE);
    let owner = if nexus_identity::active_source() == nexus_identity::ActiveIdentitySource::Nexus {
        let owner: serde_json::Value =
            serde_json::from_slice(&fs::read(&owner_file).unwrap()).unwrap();
        assert_eq!(owner["productId"], config::identifier());
        assert_eq!(owner["instanceId"], id);
        assert_eq!(owner["purpose"], "active-history");
        assert_eq!(owner["layoutVersion"], 1);
        Some(owner)
    } else {
        assert!(!owner_file.exists());
        None
    };
    fs::write(
        root.join("writer-evidence.json"),
        serde_json::to_vec_pretty(&serde_json::json!({
            "scope": "synthetic history writer only; not a window recording",
            "identifier": id, "owner": owner, "range": range,
            "history": format!("LOCALAPPDATA/{id}/history"),
        }))
        .unwrap(),
    )
    .unwrap();
    // Retain the scratch files for hashing/export before the runner cleans up.
}
