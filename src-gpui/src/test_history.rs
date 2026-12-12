//! Opt-in fixture history is restricted to an explicit scratch profile.
use std::path::Path;

pub(crate) fn enabled(
    options: &crate::Options,
    local: &Path,
    settings: &argus_app::settings::Settings,
) -> anyhow::Result<bool> {
    if std::env::var_os("ARGUS_TEST_FIXTURE_HISTORY").is_none_or(|v| v != "1") {
        return Ok(false);
    }
    anyhow::ensure!(
        options.test && options.fixture.is_some(),
        "fixture history requires fixture test mode"
    );
    anyhow::ensure!(
        argus_app::config::test_identifier_is_valid(&options.identifier),
        "fixture history requires a complete test identifier"
    );
    anyhow::ensure!(
        std::env::var_os("ARGUS_TEST_HISTORY").is_some_and(|v| v == "1"),
        "fixture history recording must be explicitly enabled"
    );
    let root = std::env::var_os("ARGUS_TEST_DATA_ROOT")
        .map(std::path::PathBuf::from)
        .ok_or_else(|| anyhow::anyhow!("fixture history requires an explicit scratch root"))?;
    anyhow::ensure!(
        root.is_absolute() && root.is_dir(),
        "invalid fixture history scratch root"
    );
    anyhow::ensure!(
        local == root.join("LOCALAPPDATA").join(&options.identifier),
        "fixture history escaped scratch profile"
    );
    anyhow::ensure!(
        settings.history_dir.is_none(),
        "fixture history rejects custom history directories"
    );
    let mut path = std::path::PathBuf::new();
    for component in local.join("history").components() {
        path.push(component);
        let meta = match std::fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e.into()),
        };
        anyhow::ensure!(
            !meta.file_type().is_symlink(),
            "fixture history rejects links"
        );
        #[cfg(windows)]
        {
            use std::os::windows::fs::MetadataExt;
            anyhow::ensure!(
                meta.file_attributes() & 0x400 == 0,
                "fixture history rejects reparse points"
            );
        }
    }
    Ok(true)
}
