//! Opt-in test override for startup settings read patience.
use std::path::Path;
use std::time::Duration;

use argus_app::settings::SettingsStore;

const MAX_PATIENCE_MS: u64 = 30_000;

pub(crate) fn read_patience(options: &crate::Options) -> Duration {
    let raw = std::env::var("ARGUS_TEST_SETTINGS_READ_PATIENCE_MS").ok();
    let root = std::env::var_os("ARGUS_TEST_DATA_ROOT").map(std::path::PathBuf::from);
    read_patience_for(options, raw.as_deref(), root.as_deref())
}

fn read_patience_for(
    options: &crate::Options,
    raw_ms: Option<&str>,
    root: Option<&Path>,
) -> Duration {
    let default = SettingsStore::read_patience(options.hidden);
    if !options.test
        || options.fixture.is_none()
        || !argus_app::config::test_identifier_is_valid(&options.identifier)
        || !root.is_some_and(Path::is_absolute)
    {
        return default;
    }
    match raw_ms.and_then(|value| value.parse::<u64>().ok()) {
        Some(ms) if ms <= MAX_PATIENCE_MS => Duration::from_millis(ms),
        _ => default,
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::time::Duration;

    use argus_app::settings::SettingsStore;

    use super::read_patience_for;
    use crate::Options;

    fn options(identifier: String) -> Options {
        Options {
            hidden: true,
            identifier,
            fixture: Some("fictional.json".into()),
            page: String::new(),
            stop_after: None,
            test: true,
            control_stdin: false,
            width: 800.0,
            height: 600.0,
        }
    }

    #[test]
    fn settings_read_patience_override_requires_fixture_identity_and_absolute_root() {
        let root = tempfile::tempdir().unwrap();
        let id = format!("{}.test.settings-unread", argus_app::config::identifier());
        let default = SettingsStore::read_patience(true);
        let mut opts = options(id);

        assert_eq!(
            read_patience_for(&opts, Some("0"), Some(root.path())),
            Duration::ZERO
        );
        assert_eq!(
            read_patience_for(&opts, Some("250"), Some(root.path())),
            Duration::from_millis(250)
        );
        assert_eq!(read_patience_for(&opts, None, Some(root.path())), default);
        assert_eq!(
            read_patience_for(&opts, Some("30001"), Some(root.path())),
            default
        );
        assert_eq!(
            read_patience_for(&opts, Some("invalid"), Some(root.path())),
            default
        );
        assert_eq!(read_patience_for(&opts, Some("0"), None), default);
        assert_eq!(
            read_patience_for(&opts, Some("0"), Some(Path::new("relative"))),
            default
        );

        opts.fixture = None;
        assert_eq!(
            read_patience_for(&opts, Some("0"), Some(root.path())),
            default
        );
        opts.fixture = Some("fictional.json".into());

        opts.test = false;
        assert_eq!(
            read_patience_for(&opts, Some("0"), Some(root.path())),
            default
        );
        opts.test = true;

        for invalid in [
            argus_app::config::identifier(),
            "dev.contoso.monitor.test.settings-unread",
        ] {
            opts.identifier = invalid.into();
            assert_eq!(
                read_patience_for(&opts, Some("0"), Some(root.path())),
                default
            );
        }
    }
}
