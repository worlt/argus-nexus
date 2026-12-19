//! One service, pipe, and protected folder for the product identity selected by the host.

use serde::Deserialize;
use std::{path::Path, sync::OnceLock};

const ARGUS_RELEASE_NAME: &str = "ArgusPrivileged";
const ARGUS_DEVELOPMENT_NAME: &str = "ArgusPrivilegedDev";
const ARGUS_RELEASE_PIPE: &str = r"\\.\pipe\Argus.Privileged.v1";
const ARGUS_DEVELOPMENT_PIPE: &str = r"\\.\pipe\Argus.Privileged.Dev.v1";
const ARGUS_RELEASE_ROOT: &str = "Argus Privileged";
const ARGUS_DEVELOPMENT_ROOT: &str = "Argus Privileged Dev";
const ARGUS_ADMIN_TASK_PREFIX: &str = "Argus";
const ARGUS_ADMIN_HANDOFF_PREFIX: &str = "Local\\Argus.Admin";
const SERVICE_ARG: &str = "--argus-service";
const SERVICE_ID_ARGUMENT: &str = "--argus-service-id";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NexusContract {
    schema_version: u32,
    product_name: String,
    formal_identifier: String,
    development_marker: String,
    workspace_hash: WorkspaceHash,
    service: ServiceNames,
    automation: AutomationNames,
    administrator: AdministratorNames,
    protected_root: ProtectedRoots,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WorkspaceHash {
    hex_length: usize,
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
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AdministratorNames {
    task_prefix: String,
    handoff_object_prefix: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ProtectedRoots {
    formal_directory: String,
    development_directory_prefix: String,
}

static NEXUS_CONTRACT: OnceLock<NexusContract> = OnceLock::new();

fn nexus_contract() -> &'static NexusContract {
    NEXUS_CONTRACT.get_or_init(|| {
        let contract: NexusContract =
            serde_json::from_str(include_str!("../../../resources/nexus-identity.json"))
                .expect("Nexus identity configuration");
        assert_eq!(contract.schema_version, 1, "Nexus identity schema version");
        assert!(contract.workspace_hash.hex_length > 0 && contract.workspace_hash.hex_length <= 64);
        contract
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Product {
    Argus,
    NexusFormal { identifier: String },
    NexusDevelopment { identifier: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ServiceIdentity {
    product: Product,
    service_name: String,
    pipe_name: String,
    protected_root: Vec<String>,
    administrator_task_prefix: String,
    administrator_handoff_prefix: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdentityConfigError {
    InvalidProfile,
    AlreadyConfigured,
}

impl std::fmt::Display for IdentityConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::InvalidProfile => "invalid Nexus service identity profile",
            Self::AlreadyConfigured => "service identity was already configured",
        })
    }
}

impl std::error::Error for IdentityConfigError {}

static CURRENT: OnceLock<ServiceIdentity> = OnceLock::new();

impl ServiceIdentity {
    fn argus(development: bool) -> Self {
        if development {
            Self {
                product: Product::Argus,
                service_name: ARGUS_DEVELOPMENT_NAME.into(),
                pipe_name: ARGUS_DEVELOPMENT_PIPE.into(),
                protected_root: vec![ARGUS_DEVELOPMENT_ROOT.into()],
                administrator_task_prefix: ARGUS_ADMIN_TASK_PREFIX.into(),
                administrator_handoff_prefix: ARGUS_ADMIN_HANDOFF_PREFIX.into(),
            }
        } else {
            Self {
                product: Product::Argus,
                service_name: ARGUS_RELEASE_NAME.into(),
                pipe_name: ARGUS_RELEASE_PIPE.into(),
                protected_root: vec![ARGUS_RELEASE_ROOT.into()],
                administrator_task_prefix: ARGUS_ADMIN_TASK_PREFIX.into(),
                administrator_handoff_prefix: ARGUS_ADMIN_HANDOFF_PREFIX.into(),
            }
        }
    }

    fn nexus(
        identifier: &str,
        service_name: &str,
        pipe_name: &str,
        protected_root: &[String],
    ) -> Result<Self, IdentityConfigError> {
        let contract = nexus_contract();
        let service = &contract.service;
        let protected = &contract.protected_root;
        let formal_id = &contract.formal_identifier;
        let expected = if identifier.eq_ignore_ascii_case(formal_id) {
            (
                Product::NexusFormal {
                    identifier: formal_id.clone(),
                },
                service.formal_name.clone(),
                service.formal_pipe.clone(),
                vec![protected.formal_directory.clone()],
            )
        } else if let Some(hash) = development_hash(identifier, formal_id, contract) {
            let hash = hash.to_ascii_lowercase();
            (
                Product::NexusDevelopment {
                    identifier: format!("{formal_id}.{}.{hash}", contract.development_marker),
                },
                format!("{}{hash}", service.development_name_prefix),
                format!(
                    "{}{hash}.{}",
                    service.development_pipe_prefix, service.pipe_version
                ),
                vec![protected.development_directory_prefix.clone(), hash],
            )
        } else {
            return Err(IdentityConfigError::InvalidProfile);
        };

        if !identifier.eq_ignore_ascii_case(product_identifier(&expected.0))
            || service_name != expected.1
            || pipe_name != expected.2
            || protected_root != expected.3
        {
            return Err(IdentityConfigError::InvalidProfile);
        }

        Ok(Self {
            product: expected.0,
            service_name: expected.1,
            pipe_name: expected.2,
            protected_root: expected.3,
            administrator_task_prefix: contract.administrator.task_prefix.clone(),
            administrator_handoff_prefix: contract.administrator.handoff_object_prefix.clone(),
        })
    }

    pub(crate) fn service_name(&self) -> &str {
        &self.service_name
    }

    pub(crate) fn pipe_name(&self) -> &str {
        &self.pipe_name
    }

    pub(crate) fn protected_root(&self) -> &[String] {
        &self.protected_root
    }

    pub(crate) fn administrator_task_name_prefix(&self, identifier: &str) -> String {
        format!("{}.{identifier}.", self.administrator_task_prefix)
    }

    pub(crate) fn administrator_task_name(&self, identifier: &str, sid: &str) -> String {
        format!("{}{sid}", self.administrator_task_name_prefix(identifier))
    }

    pub(crate) fn administrator_handoff_name(
        &self,
        sid: &str,
        nonce: &str,
        suffix: &str,
    ) -> String {
        if self.is_nexus() {
            format!(
                "{}.{}.{}.{}.{}",
                self.administrator_handoff_prefix,
                product_identifier(&self.product),
                sid,
                nonce,
                suffix
            )
        } else {
            format!("{}.{nonce}.{suffix}", self.administrator_handoff_prefix)
        }
    }

    pub(crate) fn is_nexus(&self) -> bool {
        !matches!(self.product, Product::Argus)
    }

    pub(crate) fn is_formal_instance(&self, identifier: &str) -> bool {
        match &self.product {
            Product::Argus => {
                self.service_name == ARGUS_RELEASE_NAME
                    && identifier.eq_ignore_ascii_case("dev.argus.taskmanager")
            }
            Product::NexusFormal {
                identifier: formal_identifier,
            } => identifier.eq_ignore_ascii_case(formal_identifier),
            Product::NexusDevelopment { .. } => false,
        }
    }

    pub(crate) fn product_name(&self) -> &'static str {
        if self.is_nexus() {
            &nexus_contract().product_name
        } else {
            "Argus"
        }
    }

    pub(crate) fn automation_pipe_prefix(&self) -> &'static str {
        if self.is_nexus() {
            &nexus_contract().automation.pipe_prefix
        } else {
            "Argus"
        }
    }

    pub(crate) fn instance_identifier(&self) -> Option<&str> {
        match &self.product {
            Product::Argus => None,
            Product::NexusFormal { identifier } | Product::NexusDevelopment { identifier } => {
                Some(identifier)
            }
        }
    }

    pub(crate) fn uses_argus_legacy_paths(&self) -> bool {
        matches!(self.product, Product::Argus)
    }

    pub(crate) fn is_own_service(&self, name: &str) -> bool {
        if self.uses_argus_legacy_paths() {
            name.eq_ignore_ascii_case(ARGUS_RELEASE_NAME)
                || name.eq_ignore_ascii_case(ARGUS_DEVELOPMENT_NAME)
        } else {
            name.eq_ignore_ascii_case(self.service_name())
        }
    }

    pub(crate) fn service_arguments_match(&self, args: &[String]) -> bool {
        match &self.product {
            Product::Argus => args.is_empty(),
            Product::NexusFormal { identifier } | Product::NexusDevelopment { identifier, .. } => {
                matches!(args, [flag, value]
                    if flag == SERVICE_ID_ARGUMENT && value == identifier)
            }
        }
    }

    pub(crate) fn service_command_arguments(&self) -> String {
        match &self.product {
            Product::Argus => String::new(),
            Product::NexusFormal { identifier } | Product::NexusDevelopment { identifier, .. } => {
                format!(" {SERVICE_ID_ARGUMENT} {identifier}")
            }
        }
    }

    pub(crate) fn service_command_line(&self) -> String {
        format!("{SERVICE_ARG}{}", self.service_command_arguments())
    }

    pub(crate) fn service_image_path<'a>(&self, command: &'a str) -> Option<&'a str> {
        let suffix = format!("\" {}", self.service_command_line());
        command
            .strip_prefix('"')
            .and_then(|command| command.strip_suffix(&suffix))
    }

    pub(crate) fn protected_root_in(&self, program_files: &Path) -> std::path::PathBuf {
        self.protected_root
            .iter()
            .fold(program_files.to_path_buf(), |path, component| {
                path.join(component)
            })
    }

    pub(crate) fn legacy_path_in(
        &self,
        program_files: &Path,
        protected_root: &Path,
        name: &str,
    ) -> std::path::PathBuf {
        if self.uses_argus_legacy_paths() {
            program_files.join(name)
        } else {
            protected_root.join(".legacy").join(name)
        }
    }
}

fn product_identifier(product: &Product) -> &str {
    match product {
        Product::Argus => "",
        Product::NexusFormal { identifier } | Product::NexusDevelopment { identifier, .. } => {
            identifier
        }
    }
}

pub(crate) fn current() -> &'static ServiceIdentity {
    CURRENT.get_or_init(|| ServiceIdentity::argus(cfg!(debug_assertions)))
}

pub(crate) fn service_name() -> &'static str {
    current().service_name()
}

pub(crate) fn pipe_name() -> &'static str {
    current().pipe_name()
}

pub(crate) fn protected_root() -> &'static [String] {
    current().protected_root()
}

pub(crate) fn is_nexus() -> bool {
    current().is_nexus()
}

pub(crate) fn is_own_service(name: &str) -> bool {
    current().is_own_service(name)
}

pub(crate) fn service_arguments_match(args: &[String]) -> bool {
    current().service_arguments_match(args)
}

pub(crate) fn service_command_line() -> String {
    current().service_command_line()
}

pub(crate) fn service_image_path(command: &str) -> Option<&str> {
    current().service_image_path(command)
}

/// Configures the Nexus service namespace before helper dispatch or service IPC.
pub fn configure_nexus_service_identity(
    identifier: &str,
    service_name: &str,
    pipe_name: &str,
    protected_root: &[String],
) -> Result<(), IdentityConfigError> {
    let identity = ServiceIdentity::nexus(identifier, service_name, pipe_name, protected_root)?;
    match CURRENT.set(identity.clone()) {
        Ok(()) => Ok(()),
        Err(_) if CURRENT.get() == Some(&identity) => Ok(()),
        Err(_) => Err(IdentityConfigError::AlreadyConfigured),
    }
}

/// Configures a bundled helper from the identity argument supplied by the
/// host that installed or launched it. The identifier is validated against
/// the same contract as the full identity tuple.
pub fn configure_nexus_service_identity_identifier(
    identifier: &str,
) -> Result<(), IdentityConfigError> {
    let contract = nexus_contract();
    let service = &contract.service;
    let protected = &contract.protected_root;
    if identifier.eq_ignore_ascii_case(&contract.formal_identifier) {
        return configure_nexus_service_identity(
            &contract.formal_identifier,
            &service.formal_name,
            &service.formal_pipe,
            std::slice::from_ref(&protected.formal_directory),
        );
    }
    let Some(hash) = development_hash(identifier, &contract.formal_identifier, contract) else {
        return Err(IdentityConfigError::InvalidProfile);
    };
    let hash = hash.to_ascii_lowercase();
    configure_nexus_service_identity(
        &format!(
            "{}.{}.{}",
            contract.formal_identifier, contract.development_marker, hash
        ),
        &format!("{}{hash}", service.development_name_prefix),
        &format!(
            "{}{hash}.{}",
            service.development_pipe_prefix, service.pipe_version
        ),
        &[protected.development_directory_prefix.clone(), hash],
    )
}

/// Applies and removes the optional product identity prefix used by bundled
/// task-manager helpers. Argus helpers retain their historical default.
pub fn configure_helper_identity(args: &mut Vec<String>) -> Result<(), IdentityConfigError> {
    if args.first().map(String::as_str) != Some(SERVICE_ID_ARGUMENT) {
        return Ok(());
    }
    if args.len() < 2 {
        return Err(IdentityConfigError::InvalidProfile);
    }
    let identifier = args[1].clone();
    configure_nexus_service_identity_identifier(&identifier)?;
    args.drain(..2);
    Ok(())
}

pub(crate) fn helper_identity_arguments() -> Vec<String> {
    current()
        .instance_identifier()
        .map(|identifier| vec![SERVICE_ID_ARGUMENT.into(), identifier.into()])
        .unwrap_or_default()
}

fn development_hash<'a>(
    identifier: &'a str,
    formal_id: &str,
    contract: &NexusContract,
) -> Option<&'a str> {
    let prefix = format!("{formal_id}.{}.", contract.development_marker);
    let candidate = identifier.get(..prefix.len())?;
    if !candidate.eq_ignore_ascii_case(&prefix) {
        return None;
    }
    let hash = identifier.get(prefix.len()..)?;
    (hash.len() == contract.workspace_hash.hex_length
        && hash.bytes().all(|byte| byte.is_ascii_hexdigit()))
    .then_some(hash)
}

#[cfg(test)]
mod tests {
    use super::{
        ARGUS_DEVELOPMENT_NAME, ARGUS_DEVELOPMENT_PIPE, IdentityConfigError, ServiceIdentity,
    };
    use std::path::Path;

    fn nexus_formal() -> ServiceIdentity {
        ServiceIdentity::nexus(
            "dev.worlt.argusnexus",
            "ArgusNexusPrivileged",
            r"\\.\pipe\ArgusNexus.Privileged.v1",
            &["Argus Nexus Privileged".into()],
        )
        .unwrap()
    }

    fn development(hash: &str) -> ServiceIdentity {
        let identifier = format!("dev.worlt.argusnexus.devbuild.{hash}");
        ServiceIdentity::nexus(
            &identifier,
            &format!("ArgusNexusPrivilegedDev.{hash}"),
            &format!(r"\\.\pipe\ArgusNexus.Privileged.Dev.{hash}.v1"),
            &["Argus Nexus Privileged Dev".into(), hash.into()],
        )
        .unwrap()
    }

    #[test]
    fn formal_and_each_development_workspace_have_one_matching_namespace() {
        let formal = nexus_formal();
        let first = development("0123456789ab");
        let second = development("abcdef012345");
        assert_eq!(formal.product_name(), super::nexus_contract().product_name);
        assert_eq!(first.product_name(), formal.product_name());
        assert_ne!(
            ServiceIdentity::argus(false).product_name(),
            formal.product_name()
        );
        assert_eq!(formal.service_name(), "ArgusNexusPrivileged");
        assert_eq!(formal.pipe_name(), r"\\.\pipe\ArgusNexus.Privileged.v1");
        assert_eq!(formal.automation_pipe_prefix(), "ArgusNexus");
        assert_eq!(formal.instance_identifier(), Some("dev.worlt.argusnexus"));
        assert_eq!(
            first.instance_identifier(),
            Some("dev.worlt.argusnexus.devbuild.0123456789ab")
        );
        assert_eq!(
            ServiceIdentity::argus(false).automation_pipe_prefix(),
            "Argus"
        );
        assert_eq!(ServiceIdentity::argus(false).instance_identifier(), None);
        assert_eq!(
            formal.protected_root_in(Path::new(r"C:\Fixture\Program Files")),
            Path::new(r"C:\Fixture\Program Files\Argus Nexus Privileged")
        );
        assert_ne!(first.service_name(), second.service_name());
        assert_ne!(first.pipe_name(), second.pipe_name());
        assert_ne!(first.protected_root(), second.protected_root());
        assert_eq!(
            first.protected_root_in(Path::new(r"C:\Fixture\Program Files")),
            Path::new(r"C:\Fixture\Program Files\Argus Nexus Privileged Dev\0123456789ab")
        );
    }

    #[test]
    fn only_a_matching_formal_identity_maintains_task_manager_copies() {
        let argus = ServiceIdentity::argus(false);
        let argus_development = ServiceIdentity::argus(true);
        let nexus = nexus_formal();
        let nexus_development = development("0123456789ab");

        assert!(argus.is_formal_instance("dev.argus.taskmanager"));
        assert!(!argus_development.is_formal_instance("dev.argus.taskmanager"));
        assert!(nexus.is_formal_instance("dev.worlt.argusnexus"));
        assert!(nexus.is_formal_instance("DEV.WORLT.ARGUSNEXUS"));
        assert!(!nexus.is_formal_instance("dev.argus.taskmanager"));
        assert!(
            !nexus_development.is_formal_instance("dev.worlt.argusnexus.devbuild.0123456789ab")
        );
    }

    #[test]
    fn nexus_identity_rejects_test_profiles_and_mismatched_names_or_roots() {
        let test_id = "dev.worlt.argusnexus.test.fixture-1";
        assert_eq!(
            ServiceIdentity::nexus(
                test_id,
                "ArgusNexusPrivileged",
                r"\\.\pipe\ArgusNexus.Privileged.v1",
                &["Argus Nexus Privileged".into()],
            ),
            Err(IdentityConfigError::InvalidProfile)
        );
        assert_eq!(
            ServiceIdentity::nexus(
                "dev.worlt.argusnexus.devbuild.0123456789ab",
                "ArgusNexusPrivileged",
                r"\\.\pipe\ArgusNexus.Privileged.v1",
                &["Argus Nexus Privileged".into()],
            ),
            Err(IdentityConfigError::InvalidProfile)
        );
    }

    #[test]
    fn nexus_legacy_locations_resolve_inside_its_own_root() {
        let program_files = Path::new(r"C:\Fixture\Program Files");
        let root = nexus_formal().protected_root_in(program_files);
        let runtime = nexus_formal().legacy_path_in(program_files, &root, "Argus Runtime");
        let setup = nexus_formal().legacy_path_in(program_files, &root, "Argus Sensor Setup");
        assert_eq!(runtime, root.join(".legacy").join("Argus Runtime"));
        assert_eq!(setup, root.join(".legacy").join("Argus Sensor Setup"));
        assert_ne!(runtime, program_files.join("Argus Runtime"));
        assert_ne!(setup, program_files.join("Argus Sensor Setup"));
    }

    #[test]
    fn nexus_service_arguments_are_bound_to_its_complete_identity() {
        let identity = development("0123456789ab");
        let expected = vec![
            "--argus-service-id".to_owned(),
            "dev.worlt.argusnexus.devbuild.0123456789ab".to_owned(),
        ];
        assert!(identity.service_arguments_match(&expected));
        assert!(!identity.service_arguments_match(&expected[..1]));
        let other = vec![
            expected[0].clone(),
            "dev.worlt.argusnexus.devbuild.abcdef012345".into(),
        ];
        assert!(!identity.service_arguments_match(&other));
    }

    #[test]
    fn administrator_task_and_handoff_names_include_nexus_identity_and_sid() {
        let argus = ServiceIdentity::argus(false);
        let nexus = nexus_formal();
        let sid = "S-1-5-21-1-2-3-1001";
        let nonce = "01234567-89ab-cdef-0123-456789abcdef";

        assert_eq!(
            argus.administrator_task_name("dev.argus.taskmanager", sid),
            format!("Argus.dev.argus.taskmanager.{sid}")
        );
        assert_eq!(
            argus.administrator_handoff_name(sid, nonce, "ready"),
            format!("Local\\Argus.Admin.{nonce}.ready")
        );
        assert_eq!(
            nexus.administrator_task_name("dev.worlt.argusnexus", sid),
            format!("ArgusNexus.dev.worlt.argusnexus.{sid}")
        );
        assert_eq!(
            nexus.administrator_handoff_name(sid, nonce, "ready"),
            format!("Local\\ArgusNexus.Admin.dev.worlt.argusnexus.{sid}.{nonce}.ready")
        );

        let first_workspace = development("0123456789ab");
        let first_id = "dev.worlt.argusnexus.devbuild.0123456789ab";
        let second_workspace = development("abcdef012345");
        let second_id = "dev.worlt.argusnexus.devbuild.abcdef012345";
        assert_eq!(
            first_workspace.administrator_task_name(first_id, sid),
            format!("ArgusNexus.{first_id}.{sid}")
        );
        assert_eq!(
            first_workspace.administrator_handoff_name(sid, nonce, "ready"),
            format!("Local\\ArgusNexus.Admin.{first_id}.{sid}.{nonce}.ready")
        );
        assert_ne!(
            first_workspace.administrator_task_name(first_id, sid),
            second_workspace.administrator_task_name(second_id, sid)
        );
        assert_ne!(
            first_workspace.administrator_handoff_name(sid, nonce, "ready"),
            second_workspace.administrator_handoff_name(sid, nonce, "ready")
        );
    }

    #[test]
    fn service_image_command_requires_the_exact_product_and_workspace_arguments() {
        let identity = development("0123456789ab");
        let own = format!(
            r#""C:\Fixture\Argus Nexus Privileged Dev\0123456789ab\argus-service.exe" {}"#,
            identity.service_command_line()
        );
        assert_eq!(
            identity.service_image_path(&own),
            Some(r"C:\Fixture\Argus Nexus Privileged Dev\0123456789ab\argus-service.exe")
        );
        let other_workspace = own.replace("0123456789ab", "abcdef012345");
        assert_eq!(identity.service_image_path(&other_workspace), None);
        let argus_command = own.replace(&identity.service_command_line(), "--argus-service");
        assert_eq!(identity.service_image_path(&argus_command), None);
        assert_eq!(identity.service_image_path(&format!("{own} ")), None);
    }

    #[test]
    fn argus_keeps_its_historical_service_and_legacy_directory_names() {
        let argus = ServiceIdentity::argus(true);
        let programs = Path::new(r"C:\Fixture\Program Files");
        let root = argus.protected_root_in(programs);
        assert_eq!(argus.service_name(), ARGUS_DEVELOPMENT_NAME);
        assert_eq!(argus.pipe_name(), ARGUS_DEVELOPMENT_PIPE);
        assert_eq!(
            argus.legacy_path_in(programs, &root, "Argus Runtime"),
            programs.join("Argus Runtime")
        );
    }
}
