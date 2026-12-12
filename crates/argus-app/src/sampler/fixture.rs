//! Explicit fixture-only history worker; never constructs a native collector.
use super::{Control, Sampler};
use argus_core::history::{self, HistoryRecorder};
use std::sync::mpsc;

pub(super) fn spawn() -> Sampler {
    let (tx, rx) = mpsc::channel();
    std::thread::Builder::new()
        .name("argus-fixture-history".into())
        .spawn(move || {
            let mut directory = None;
            let mut recorder: Option<HistoryRecorder> = None;
            let mut options = history::HistoryOptions::default();
            let mut samples = 0u64;
            let mut first = None;
            while let Ok(control) = rx.recv() {
                match control {
                    Control::SetHistoryOptions(_, value) => {
                        options = value;
                        if let Some(rec) = &mut recorder {
                            rec.configure(options.recording);
                        }
                    }
                    Control::SetHistoryDir(dir) => {
                        drop(recorder.take());
                        directory = dir;
                    }
                    Control::FixtureSample(snapshot) => {
                        if let Some(dir) = &directory {
                            let rec = recorder.get_or_insert_with(|| {
                                let mut rec = HistoryRecorder::new(dir.clone());
                                rec.configure(options.recording);
                                rec
                            });
                            first.get_or_insert(snapshot.timestamp);
                            rec.record(&snapshot);
                            samples += 1;
                        }
                    }
                    Control::InspectFixtureHistory(reply) => {
                        // Close the writer before reading: evidence must come from disk.
                        drop(recorder.take());
                        let range = directory.as_deref().and_then(history::range);
                        let frame = directory
                            .as_deref()
                            .zip(first)
                            .and_then(|(dir, ts)| history::frame(dir, ts));
                        let owner = directory.as_ref().and_then(|dir| {
                            std::fs::read(dir.join(history::NEXUS_OWNER_FILE))
                                .ok()
                                .and_then(|bytes| {
                                    serde_json::from_slice::<serde_json::Value>(&bytes).ok()
                                })
                        });
                        let _ = reply.send(serde_json::json!({
                            "synthetic": true, "nativeCollection": false,
                            "samples": samples, "range": range, "frame": frame, "owner": owner
                        }));
                    }
                    Control::Shutdown(reply) => {
                        drop(recorder);
                        let _ = reply.send(());
                        return;
                    }
                    _ => {}
                }
            }
        })
        .expect("spawn fixture history worker");
    Sampler { tx }
}
