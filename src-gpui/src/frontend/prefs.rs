//! Native preferences and their migrations, in `argus_view_logic::prefs`
//! (no GPUI).
pub use argus_view_logic::prefs::*;

use argus_app::preferences::FilePreferenceStore;
use serde_json::Value;
use std::{collections::BTreeMap, io, path::PathBuf, sync::Arc};

/// Adapter wrapping [`FilePreferenceStore`] as an [`argus_view_logic::prefs::PreferenceStore`].
struct HostFileStore(FilePreferenceStore);

impl PreferenceStore for HostFileStore {
    fn load(&self) -> io::Result<BTreeMap<String, Value>> {
        self.0.load()
    }

    fn apply(&self, entries: Vec<(String, Option<Value>)>) -> io::Result<()> {
        self.0.apply(entries)
    }

    fn valid_key(&self, key: &str) -> bool {
        FilePreferenceStore::valid_key(key)
    }
}

/// Extension adding file-backed [`Prefs::load`] for the desktop GPUI frontend.
pub trait PrefsFileExt {
    fn load(path: PathBuf) -> Self;
}

impl PrefsFileExt for Prefs {
    fn load(path: PathBuf) -> Self {
        Self::with_store(Arc::new(HostFileStore(FilePreferenceStore::new(path))))
    }
}

/// A queued write keeps its report sender alive after the view goes away.
pub(super) fn forward_outcomes(prefs: &mut Prefs, host: crate::native_runtime::Host) {
    let Some(outcomes) = prefs.outcomes() else {
        return;
    };
    if let Err(error) = std::thread::Builder::new()
        .name("prefs-outcomes".into())
        .spawn(move || {
            while let Ok(saved) = outcomes.recv() {
                host.emit(crate::native_runtime::HostEvent::PreferencesWritten(saved));
            }
        })
    {
        log::warn!("preference reporting unavailable: {:?}", error.kind());
    }
}
