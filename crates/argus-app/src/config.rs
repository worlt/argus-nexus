//! Release metadata shared by the application adapters.
pub const PROXY_PRESETS: [&str; 3] = [
    "https://gh-proxy.com/",
    "https://gh-proxy.org/",
    "https://ghfast.top/",
];
static MANIFEST: std::sync::OnceLock<serde_json::Value> = std::sync::OnceLock::new();

/// Distribution is a build capability, never a saved preference or a CI flag.
/// Nexus enables GitHub Releases + proxy distribution only when its own
/// repository link and update trust configuration are built in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Distribution {
    Configured,
    Unconfigured,
}

impl Distribution {
    pub const fn update_disabled_key(self) -> Option<&'static str> {
        match self {
            Self::Configured => None,
            Self::Unconfigured => Some("updater.channelUnconfigured"),
        }
    }
}

pub fn distribution() -> Distribution {
    match crate::nexus_identity::active_source() {
        crate::nexus_identity::ActiveIdentitySource::UpstreamManifest => Distribution::Unconfigured,
        crate::nexus_identity::ActiveIdentitySource::Nexus => Distribution::Configured,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum BuildKind {
    Development,
    Test,
    Stable,
}

impl BuildKind {
    pub fn label_key(self) -> &'static str {
        match self {
            Self::Development => "common.build.development",
            Self::Test => "common.build.test",
            Self::Stable => "common.build.stable",
        }
    }
}

/// The installed artifact's identity is independent of its update feed.
pub fn build_kind(display_version: &str, development: bool) -> BuildKind {
    if development {
        BuildKind::Development
    } else if display_version.contains(['-', '+']) {
        BuildKind::Test
    } else {
        BuildKind::Stable
    }
}

pub fn product_name() -> &'static str {
    match crate::nexus_identity::active_source() {
        crate::nexus_identity::ActiveIdentitySource::UpstreamManifest => {
            manifest()["productName"].as_str().expect("product name")
        }
        crate::nexus_identity::ActiveIdentitySource::Nexus => crate::nexus_identity::product_name(),
    }
}

/// File installed by this product's installer. The Nexus name is part of its
/// on-disk identity, while the upstream product keeps its original filename.
pub fn installed_binary_name() -> &'static str {
    match crate::nexus_identity::active_source() {
        crate::nexus_identity::ActiveIdentitySource::UpstreamManifest => "argus.exe",
        crate::nexus_identity::ActiveIdentitySource::Nexus => "ArgusNexus.exe",
    }
}

/// Older Nexus installers and existing shortcuts use this compatibility name.
pub fn legacy_installed_binary_name() -> Option<&'static str> {
    matches!(
        crate::nexus_identity::active_source(),
        crate::nexus_identity::ActiveIdentitySource::Nexus
    )
    .then_some("argus.exe")
}

pub fn identifier() -> &'static str {
    match crate::nexus_identity::active_source() {
        crate::nexus_identity::ActiveIdentitySource::UpstreamManifest => manifest()["identifier"]
            .as_str()
            .expect("application identifier"),
        crate::nexus_identity::ActiveIdentitySource::Nexus => {
            crate::nexus_identity::formal_identifier()
        }
    }
}

pub fn automation_pipe_prefix() -> &'static str {
    match crate::nexus_identity::active_source() {
        crate::nexus_identity::ActiveIdentitySource::UpstreamManifest => "Argus",
        crate::nexus_identity::ActiveIdentitySource::Nexus => {
            crate::nexus_identity::automation_pipe_prefix()
        }
    }
}

pub fn mcp_server_name() -> &'static str {
    match crate::nexus_identity::active_source() {
        crate::nexus_identity::ActiveIdentitySource::UpstreamManifest => "argus",
        crate::nexus_identity::ActiveIdentitySource::Nexus => {
            crate::nexus_identity::mcp_server_name()
        }
    }
}

pub fn installer_log_prefix() -> &'static str {
    match crate::nexus_identity::active_source() {
        crate::nexus_identity::ActiveIdentitySource::UpstreamManifest => "Argus-installer",
        crate::nexus_identity::ActiveIdentitySource::Nexus => {
            crate::nexus_identity::installer_log_prefix()
        }
    }
}
/// A compiled development profile remains stable when the executable is copied
/// for hot reload, while independent worktrees never share settings or locks.
/// `scripts/dev-data.mjs` mirrors this derivation; change both together.
pub fn development_identifier(workspace: &str) -> String {
    crate::nexus_identity::development_identifier(identifier(), workspace)
}
pub fn valid_identifier(identifier: &str) -> bool {
    crate::nexus_identity::valid_identifier(identifier)
}
pub fn test_identifier_is_valid(candidate: &str) -> bool {
    crate::nexus_identity::test_identifier_is_valid(candidate, identifier())
}
pub fn runtime_identifier_is_valid(
    candidate: &str,
    test_mode: bool,
    development_build: bool,
) -> bool {
    crate::nexus_identity::runtime_identifier_is_valid(
        candidate,
        identifier(),
        test_mode,
        development_build,
    )
}
pub fn manifest() -> &'static serde_json::Value {
    MANIFEST.get_or_init(|| {
        serde_json::from_str(include_str!("../../../resources/app.json"))
            .expect("application manifest")
    })
}
pub fn app_title() -> String {
    if cfg!(debug_assertions) {
        argus_core::tr!("app.devTitle")
    } else {
        product_name().into()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn active_metadata_and_runtime_wrappers_match_shared_fixture() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/identity-activation.json"))
                .unwrap();
        let active = fixture["products"]
            .as_array()
            .unwrap()
            .iter()
            .find(|product| product["identifier"].as_str() == Some(super::identifier()))
            .unwrap();
        assert_eq!(active["productName"].as_str(), Some(super::product_name()));
        assert_eq!(super::installed_binary_name(), "ArgusNexus.exe");
        assert_eq!(super::legacy_installed_binary_name(), Some("argus.exe"));
        let modes = [(false, false), (false, true), (true, false), (true, true)];
        for product in fixture["products"].as_array().unwrap() {
            for profile in fixture["profiles"].as_array().unwrap() {
                let candidate = format!(
                    "{}{}",
                    product["identifier"].as_str().unwrap(),
                    profile["suffix"].as_str().unwrap()
                );
                for (index, (test_mode, development_build)) in modes.iter().copied().enumerate() {
                    let expected =
                        product == active && profile["accepted"][index].as_bool().unwrap();
                    assert_eq!(
                        super::runtime_identifier_is_valid(
                            &candidate,
                            test_mode,
                            development_build
                        ),
                        expected,
                        "{candidate}: test={test_mode}, development={development_build}"
                    );
                }
                assert_eq!(
                    super::test_identifier_is_valid(&candidate),
                    product == active && profile["accepted"][2].as_bool().unwrap(),
                );
            }
        }
    }

    #[test]
    fn nexus_distribution_is_configured_for_active_nexus_identity() {
        assert_eq!(super::distribution(), super::Distribution::Configured);
        assert!(super::distribution().update_disabled_key().is_none());
        assert!(super::manifest()["updater"]["pubkey"].as_str().is_some());
    }

    #[test]
    fn build_identity_distinguishes_profiles_and_non_release_versions() {
        use super::{BuildKind, build_kind};
        assert_eq!(build_kind("0.4.0", false), BuildKind::Stable);
        for version in [
            "0.4.0+672.g1234567",
            "0.4.1-beta.2",
            "0.4.1-rc.1+673.g7654321",
        ] {
            assert_eq!(build_kind(version, false), BuildKind::Test);
            assert_eq!(build_kind(version, true), BuildKind::Development);
        }
        assert_eq!(build_kind("0.4.0", true), BuildKind::Development);
    }

    #[test]
    fn development_profiles_are_stable_and_isolated_by_workspace() {
        let one = super::development_identifier("D:/Projects/Argus/src-gpui");
        assert!(super::valid_identifier(&one));
        assert_ne!(one, super::identifier());
        // scripts/dev-data.mjs derives the same name to find a development profile.
        assert_eq!(
            one,
            format!("{}.devbuild.2d4d646ed1c5", super::identifier())
        );
        assert_ne!(
            one,
            super::development_identifier("D:/Projects/Argus-worktree/src-gpui")
        );
        assert_eq!(
            one,
            super::development_identifier("D:/Projects/Argus/src-gpui")
        );
        if cfg!(windows) {
            assert_eq!(
                one,
                super::development_identifier("d:\\projects\\argus\\src-gpui")
            );
        }
    }

    #[test]
    fn active_metadata_matches_nexus_identity() {
        assert_eq!(super::product_name(), "Argus Nexus");
        assert_eq!(super::identifier(), "dev.worlt.argusnexus");
        assert_eq!(super::automation_pipe_prefix(), "ArgusNexus");
        assert_eq!(super::mcp_server_name(), "argus-nexus");
        assert_eq!(super::installer_log_prefix(), "Argus-Nexus-installer");
        assert_eq!(
            crate::nexus_identity::active_source(),
            crate::nexus_identity::ActiveIdentitySource::Nexus
        );
    }
    #[test]
    fn identifiers_cannot_escape_the_application_directory() {
        for value in [
            "",
            ".",
            "..",
            "...",
            "dev/argus",
            "dev\\argus",
            "dev.argus.",
            ".dev.argus",
        ] {
            assert!(!super::valid_identifier(value));
        }
        assert!(super::valid_identifier(super::identifier()));
    }
}
