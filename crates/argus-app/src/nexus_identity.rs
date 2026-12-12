//! Inactive Nexus product identity and path rules.
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveIdentitySource {
    UpstreamManifest,
    Nexus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfileKind {
    Formal,
    Development,
    Test,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NexusIdentity {
    kind: ProfileKind,
    identifier: String,
    suffix: Option<String>,
}

impl NexusIdentity {
    pub fn kind(&self) -> ProfileKind {
        self.kind
    }

    pub fn identifier(&self) -> &str {
        &self.identifier
    }

    pub fn product_name(&self) -> &'static str {
        &contract().product_name
    }

    pub fn publisher(&self) -> &'static str {
        &contract().publisher
    }

    pub fn service_name(&self) -> Option<String> {
        let service = &contract().service;
        match self.kind {
            ProfileKind::Formal => Some(service.formal_name.clone()),
            ProfileKind::Development => Some(format!(
                "{}{}",
                service.development_name_prefix,
                self.suffix.as_deref().expect("development workspace hash")
            )),
            ProfileKind::Test => None,
        }
    }

    pub fn service_pipe(&self) -> Option<String> {
        let service = &contract().service;
        match self.kind {
            ProfileKind::Formal => Some(service.formal_pipe.clone()),
            ProfileKind::Development => Some(format!(
                "{}{}.{}",
                service.development_pipe_prefix,
                self.suffix.as_deref().expect("development workspace hash"),
                service.pipe_version
            )),
            ProfileKind::Test => None,
        }
    }

    pub fn installation_directory(&self) -> Option<&'static str> {
        (self.kind == ProfileKind::Formal).then_some(contract().installation_directory.as_str())
    }

    pub fn protected_root_components(&self) -> Option<Vec<String>> {
        let protected = &contract().protected_root;
        match self.kind {
            ProfileKind::Formal => Some(vec![protected.formal_directory.clone()]),
            ProfileKind::Development => Some(vec![
                protected.development_directory_prefix.clone(),
                self.suffix
                    .as_deref()
                    .expect("development workspace hash")
                    .into(),
            ]),
            ProfileKind::Test => None,
        }
    }

    pub fn paths(&self, roots: &PathRoots<'_>) -> DerivedPaths {
        let config = contract();
        let (roaming_root, local_root) = match (self.kind, roots.test_data_root) {
            (ProfileKind::Test, Some(test_root)) => (
                test_root.join(&config.test_data_directories.roaming),
                test_root.join(&config.test_data_directories.local),
            ),
            _ => (roots.roaming.to_path_buf(), roots.local.to_path_buf()),
        };
        let roaming = roaming_root.join(&self.identifier);
        let local = local_root.join(&self.identifier);
        let history = local.join(&config.history_directory);
        let installation = self
            .installation_directory()
            .map(|directory| roots.program_files.join(directory));
        let protected_root = self.protected_root_components().map(|components| {
            components
                .iter()
                .fold(roots.program_files.to_path_buf(), |path, part| {
                    path.join(part)
                })
        });

        DerivedPaths {
            roaming,
            local,
            history,
            installation,
            protected_root,
        }
    }
}

pub struct PathRoots<'a> {
    pub roaming: &'a Path,
    pub local: &'a Path,
    pub program_files: &'a Path,
    pub test_data_root: Option<&'a Path>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DerivedPaths {
    pub roaming: PathBuf,
    pub local: PathBuf,
    pub history: PathBuf,
    pub installation: Option<PathBuf>,
    pub protected_root: Option<PathBuf>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Contract {
    schema_version: u32,
    active_identity_source: String,
    product_name: String,
    publisher: String,
    formal_identifier: String,
    reserved_identifier_prefixes: Vec<String>,
    development_marker: String,
    test_marker: String,
    workspace_hash: WorkspaceHash,
    test_tag_characters: String,
    test_data_root_environment_variable: String,
    test_data_directories: TestDataDirectories,
    installation_directory: String,
    service: ServiceNames,
    automation: AutomationNames,
    installer_log_prefix: String,
    protected_root: ProtectedRoots,
    history_directory: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WorkspaceHash {
    algorithm: String,
    hex_length: usize,
    normalize_windows_paths: bool,
}

#[derive(Deserialize)]
struct TestDataDirectories {
    roaming: String,
    local: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ServiceNames {
    formal_name: String,
    formal_pipe: String,
    development_name_prefix: String,
    development_pipe_prefix: String,
    pipe_version: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AutomationNames {
    pipe_prefix: String,
    mcp_server_name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProtectedRoots {
    formal_directory: String,
    development_directory_prefix: String,
}

static CONTRACT: OnceLock<Contract> = OnceLock::new();

fn contract() -> &'static Contract {
    CONTRACT.get_or_init(|| {
        let contract: Contract =
            serde_json::from_str(include_str!("../../../resources/nexus-identity.json"))
                .expect("Nexus identity configuration");
        assert_eq!(contract.schema_version, 1, "Nexus identity schema version");
        assert_eq!(contract.workspace_hash.algorithm, "sha256");
        assert!(contract.workspace_hash.hex_length > 0 && contract.workspace_hash.hex_length <= 64);
        contract
    })
}

pub fn active_source() -> ActiveIdentitySource {
    match contract().active_identity_source.as_str() {
        "upstreamManifest" => ActiveIdentitySource::UpstreamManifest,
        "nexus" => ActiveIdentitySource::Nexus,
        _ => panic!("invalid active identity source"),
    }
}

pub fn product_name() -> &'static str {
    &contract().product_name
}

pub fn publisher() -> &'static str {
    &contract().publisher
}

pub fn automation_pipe_prefix() -> &'static str {
    &contract().automation.pipe_prefix
}

pub fn mcp_server_name() -> &'static str {
    &contract().automation.mcp_server_name
}

pub fn installer_log_prefix() -> &'static str {
    &contract().installer_log_prefix
}

pub fn formal_identifier() -> &'static str {
    let identifier = contract().formal_identifier.as_str();
    assert!(
        valid_identifier(identifier) && !is_reserved_identifier(identifier),
        "Nexus formal identifier is invalid or reserved"
    );
    identifier
}

pub fn test_data_root_environment_variable() -> &'static str {
    &contract().test_data_root_environment_variable
}

pub fn workspace_hash(workspace: &str) -> String {
    let rules = &contract().workspace_hash;
    let normalized = if cfg!(windows) && rules.normalize_windows_paths {
        workspace.replace('\\', "/").to_lowercase()
    } else {
        workspace.to_owned()
    };
    Sha256::digest(normalized.as_bytes())[..rules.hex_length / 2 + rules.hex_length % 2]
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>()[..rules.hex_length]
        .to_owned()
}

pub fn development_identifier(base_identifier: &str, workspace: &str) -> String {
    format!(
        "{base_identifier}.{}.{}",
        contract().development_marker,
        workspace_hash(workspace)
    )
}

pub fn valid_identifier(identifier: &str) -> bool {
    identifier.len() <= 128
        && identifier.contains('.')
        && identifier.split('.').all(|part| {
            !part.is_empty()
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
        })
}

pub fn runtime_identifier_is_valid(
    identifier: &str,
    base_identifier: &str,
    test_mode: bool,
    development_build: bool,
) -> bool {
    if !valid_identifier(identifier) {
        return false;
    }
    if test_mode {
        return test_identifier_is_valid(identifier, base_identifier);
    }
    if development_build {
        return profile_suffix(identifier, base_identifier, &contract().development_marker)
            .is_some_and(valid_workspace_hash)
            || profile_suffix(identifier, base_identifier, &contract().test_marker)
                .is_some_and(valid_test_tag);
    }
    identifier.eq_ignore_ascii_case(base_identifier)
}

/// A complete test profile of this product, never a formal or development id.
pub fn test_identifier_is_valid(identifier: &str, base_identifier: &str) -> bool {
    valid_identifier(identifier)
        && profile_suffix(identifier, base_identifier, &contract().test_marker)
            .is_some_and(valid_test_tag)
}

fn profile_suffix<'a>(identifier: &'a str, base_identifier: &str, marker: &str) -> Option<&'a str> {
    let prefix = format!("{base_identifier}.{marker}.");
    identifier
        .get(..prefix.len())
        .filter(|candidate| candidate.eq_ignore_ascii_case(&prefix))
        .map(|_| &identifier[prefix.len()..])
}

fn valid_workspace_hash(suffix: &str) -> bool {
    let length = contract().workspace_hash.hex_length;
    suffix.len() == length && suffix.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn valid_test_tag(tag: &str) -> bool {
    !tag.is_empty()
        && tag.split('.').all(|part| {
            !part.is_empty()
                && part.bytes().all(|byte| {
                    contract()
                        .test_tag_characters
                        .bytes()
                        .any(|allowed| allowed == byte)
                })
        })
}

fn is_reserved_identifier(identifier: &str) -> bool {
    contract()
        .reserved_identifier_prefixes
        .iter()
        .any(|prefix| {
            identifier.eq_ignore_ascii_case(prefix)
                || identifier
                    .get(..prefix.len() + 1)
                    .is_some_and(|candidate| candidate.eq_ignore_ascii_case(&format!("{prefix}.")))
        })
}

pub fn profile_for_identifier(identifier: &str) -> Option<NexusIdentity> {
    if !valid_identifier(identifier) || is_reserved_identifier(identifier) {
        return None;
    }

    let formal = formal_identifier();
    if identifier.eq_ignore_ascii_case(formal) {
        return Some(NexusIdentity {
            kind: ProfileKind::Formal,
            identifier: identifier.to_owned(),
            suffix: None,
        });
    }

    if let Some(hash) = profile_suffix(identifier, formal, &contract().development_marker)
        .filter(|hash| valid_workspace_hash(hash))
    {
        return Some(NexusIdentity {
            kind: ProfileKind::Development,
            identifier: identifier.to_owned(),
            suffix: Some(hash.to_ascii_lowercase()),
        });
    }

    profile_suffix(identifier, formal, &contract().test_marker)
        .filter(|tag| valid_test_tag(tag))
        .map(|tag| NexusIdentity {
            kind: ProfileKind::Test,
            identifier: identifier.to_owned(),
            suffix: Some(tag.to_owned()),
        })
}

pub fn formal_profile() -> NexusIdentity {
    profile_for_identifier(formal_identifier()).expect("valid formal Nexus identity")
}

pub fn development_profile(workspace: &str) -> NexusIdentity {
    let identifier = development_identifier(formal_identifier(), workspace);
    profile_for_identifier(&identifier).expect("valid development Nexus identity")
}

pub fn test_profile(tag: &str) -> Option<NexusIdentity> {
    let identifier = format!("{}.{}.{}", formal_identifier(), contract().test_marker, tag);
    profile_for_identifier(&identifier)
}

#[cfg(test)]
mod tests {
    use super::{ActiveIdentitySource, PathRoots, ProfileKind};
    use std::path::Path;

    #[test]
    fn dual_identity_runtime_matrix_matches_shared_fixture() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("../tests/fixtures/identity-activation.json"))
                .unwrap();
        let products = fixture["products"].as_array().unwrap();
        let modes = [(false, false), (false, true), (true, false), (true, true)];
        for product in products {
            let base = product["identifier"].as_str().unwrap();
            for profile in fixture["profiles"].as_array().unwrap() {
                let candidate = format!("{base}{}", profile["suffix"].as_str().unwrap());
                for (index, (test_mode, development_build)) in modes.iter().copied().enumerate() {
                    assert_eq!(
                        super::runtime_identifier_is_valid(
                            &candidate,
                            base,
                            test_mode,
                            development_build,
                        ),
                        profile["accepted"][index].as_bool().unwrap(),
                        "{candidate}: test={test_mode}, development={development_build}"
                    );
                    for other in products
                        .iter()
                        .filter(|other| other["identifier"] != product["identifier"])
                    {
                        assert!(!super::runtime_identifier_is_valid(
                            &candidate,
                            other["identifier"].as_str().unwrap(),
                            test_mode,
                            development_build,
                        ));
                    }
                }
                assert_eq!(
                    super::test_identifier_is_valid(&candidate, base),
                    profile["accepted"][2].as_bool().unwrap(),
                );
            }
        }
    }

    #[test]
    fn the_upstream_identity_remains_active_and_nexus_profiles_are_unactivated() {
        assert_eq!(
            super::active_source(),
            ActiveIdentitySource::UpstreamManifest
        );
        assert_eq!(super::formal_identifier(), "dev.worlt.argusnexus");
        assert_eq!(
            super::contract().reserved_identifier_prefixes,
            ["dev.argus.taskmanager"]
        );
        assert_eq!(super::automation_pipe_prefix(), "ArgusNexus");
        assert_eq!(super::mcp_server_name(), "argus-nexus");
        assert_eq!(super::installer_log_prefix(), "Argus-Nexus-installer");
    }

    #[test]
    fn profiles_share_the_configured_workspace_hash_and_keep_roles_separate() {
        let formal = super::formal_profile();
        let development = super::development_profile("D:/Projects/Argus/src-gpui");
        let test = super::test_profile("fixture-1").expect("valid test tag");

        assert_eq!(formal.identifier(), "dev.worlt.argusnexus");
        assert_eq!(
            development.identifier(),
            "dev.worlt.argusnexus.devbuild.2d4d646ed1c5"
        );
        assert_eq!(
            development.service_name().as_deref(),
            Some("ArgusNexusPrivilegedDev.2d4d646ed1c5")
        );
        assert_eq!(
            development.service_pipe().as_deref(),
            Some(r"\\.\pipe\ArgusNexus.Privileged.Dev.2d4d646ed1c5.v1")
        );
        assert_eq!(test.identifier(), "dev.worlt.argusnexus.test.fixture-1");
        assert_eq!(test.kind(), ProfileKind::Test);
        assert_eq!(test.service_name(), None);
        assert_eq!(test.service_pipe(), None);
        assert_eq!(test.installation_directory(), None);
        assert_eq!(test.protected_root_components(), None);
    }

    #[test]
    fn profile_paths_are_derived_from_fictitious_roots_without_io() {
        let roots = PathRoots {
            roaming: Path::new(r"C:\Fixtures\Roaming"),
            local: Path::new(r"C:\Fixtures\Local"),
            program_files: Path::new(r"C:\Fixtures\Program Files"),
            test_data_root: Some(Path::new(r"C:\Fixtures\Test Root")),
        };

        let formal = super::formal_profile().paths(&roots);
        assert_eq!(
            formal.roaming,
            Path::new(r"C:\Fixtures\Roaming\dev.worlt.argusnexus")
        );
        assert_eq!(
            formal.local,
            Path::new(r"C:\Fixtures\Local\dev.worlt.argusnexus")
        );
        assert_eq!(
            formal.history,
            Path::new(r"C:\Fixtures\Local\dev.worlt.argusnexus\history")
        );
        assert_eq!(
            formal.installation.as_deref(),
            Some(Path::new(r"C:\Fixtures\Program Files\Argus Nexus"))
        );
        assert_eq!(
            formal.protected_root.as_deref(),
            Some(Path::new(
                r"C:\Fixtures\Program Files\Argus Nexus Privileged"
            ))
        );

        let development = super::development_profile("D:/Projects/Argus/src-gpui").paths(&roots);
        assert_eq!(development.installation, None);
        assert_eq!(
            development.protected_root.as_deref(),
            Some(Path::new(
                r"C:\Fixtures\Program Files\Argus Nexus Privileged Dev\2d4d646ed1c5"
            ))
        );

        let test = super::test_profile("fixture-1")
            .expect("valid test tag")
            .paths(&roots);
        assert_eq!(
            test.roaming,
            Path::new(r"C:\Fixtures\Test Root\APPDATA\dev.worlt.argusnexus.test.fixture-1")
        );
        assert_eq!(
            test.local,
            Path::new(r"C:\Fixtures\Test Root\LOCALAPPDATA\dev.worlt.argusnexus.test.fixture-1")
        );
        assert_eq!(test.installation, None);
        assert_eq!(test.protected_root, None);
    }

    #[test]
    fn nexus_profiles_reject_the_original_product_and_malformed_overrides() {
        for identifier in [
            "dev.argus.taskmanager",
            "dev.argus.taskmanager.devbuild.2d4d646ed1c5",
            "dev.argus.taskmanager.test.fixture-1",
            "dev.worlt.argusnexus.devbuild.short",
            "dev.worlt.argusnexus.test.bad_tag",
            "dev.worlt.otherproduct.test.fixture-1",
        ] {
            assert!(
                super::profile_for_identifier(identifier).is_none(),
                "{identifier}"
            );
        }
        assert!(super::test_profile("fixture/1").is_none());
        assert!(super::test_profile("").is_none());
        assert!(super::test_profile("startup.abcdef12").is_some());
    }

    #[test]
    fn runtime_identifier_overrides_stay_with_the_active_product_profile() {
        let active = "dev.argus.taskmanager";
        assert!(super::runtime_identifier_is_valid(
            "dev.argus.taskmanager.devbuild.2d4d646ed1c5",
            active,
            false,
            true
        ));
        assert!(super::runtime_identifier_is_valid(
            "dev.argus.taskmanager.test.fixture-1",
            active,
            false,
            true
        ));
        assert!(super::runtime_identifier_is_valid(
            "dev.argus.taskmanager.test.fixture-1",
            active,
            true,
            false
        ));
        assert!(!super::runtime_identifier_is_valid(
            "dev.argus.taskmanager",
            active,
            false,
            true
        ));
        assert!(!super::runtime_identifier_is_valid(
            "dev.worlt.argusnexus",
            active,
            false,
            true
        ));
        assert!(!super::runtime_identifier_is_valid(
            "dev.argus.taskmanager.devbuild.2d4d646ed1c5",
            active,
            true,
            true
        ));
        assert!(super::runtime_identifier_is_valid(
            active, active, false, false
        ));
        assert!(!super::runtime_identifier_is_valid(
            "dev.argus.taskmanager.test.fixture-1",
            active,
            false,
            false
        ));
    }
}
