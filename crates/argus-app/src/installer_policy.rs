//! Installation target ownership and alias checks.

use std::path::{Component, Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rejection {
    OtherInstallation,
    ProtectedPath,
    ApplicationData,
    ReparsePoint,
    InvalidPath,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RestrictedRoots {
    pub other_installations: Vec<PathBuf>,
    pub protected: Vec<PathBuf>,
    pub data: Vec<PathBuf>,
}

/// Checks the path without touching the filesystem. Every restricted root is
/// compared as a complete path component, so names such as Argus2 do not
/// collide with Argus.
pub fn reject_target(
    target: &Path,
    roots: &RestrictedRoots,
    has_reparse_point: bool,
) -> Option<Rejection> {
    if !target.is_absolute() || normalized_components(target).is_none() {
        return Some(Rejection::InvalidPath);
    }
    if has_reparse_point {
        return Some(Rejection::ReparsePoint);
    }
    if roots
        .other_installations
        .iter()
        .any(|root| overlaps(target, root))
    {
        return Some(Rejection::OtherInstallation);
    }
    if roots.protected.iter().any(|root| overlaps(target, root)) {
        return Some(Rejection::ProtectedPath);
    }
    if roots.data.iter().any(|root| overlaps(target, root)) {
        return Some(Rejection::ApplicationData);
    }
    None
}

pub fn overlaps(left: &Path, right: &Path) -> bool {
    let Some(left) = normalized_components(left) else {
        return false;
    };
    let Some(right) = normalized_components(right) else {
        return false;
    };
    left.starts_with(&right) || right.starts_with(&left)
}

fn normalized_components(path: &Path) -> Option<Vec<String>> {
    let mut result = Vec::new();
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => {
                result.push(prefix.as_os_str().to_string_lossy().to_ascii_lowercase())
            }
            Component::RootDir => result.push(String::from("\\")),
            Component::Normal(name) => result.push(name.to_string_lossy().to_ascii_lowercase()),
            Component::CurDir => {}
            Component::ParentDir => return None,
        }
    }
    (!result.is_empty()).then_some(result)
}

pub fn has_reparse_point(target: &Path) -> bool {
    target.ancestors().any(|path| {
        std::fs::symlink_metadata(path)
            .map(|metadata| is_reparse_point(&metadata))
            .unwrap_or(false)
    })
}

#[cfg(windows)]
fn is_reparse_point(metadata: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;

    const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
    metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
}

#[cfg(not(windows))]
fn is_reparse_point(metadata: &std::fs::Metadata) -> bool {
    metadata.file_type().is_symlink()
}

#[cfg(test)]
mod tests {
    use super::{Rejection, RestrictedRoots, overlaps, reject_target};
    use std::path::Path;

    fn roots() -> RestrictedRoots {
        RestrictedRoots {
            other_installations: vec![Path::new(r"C:\Fixtures\Program Files\Argus").into()],
            protected: vec![
                Path::new(r"C:\Fixtures\Program Files\Argus Nexus Privileged").into(),
                Path::new(r"C:\Fixtures\Program Files\Argus Privileged").into(),
            ],
            data: vec![
                Path::new(r"C:\Fixtures\Roaming\dev.worlt.argusnexus").into(),
                Path::new(r"C:\Fixtures\Local\dev.argus.taskmanager").into(),
            ],
        }
    }

    #[test]
    fn rejects_other_product_and_restricted_parent_or_child_paths() {
        let roots = roots();
        assert_eq!(
            reject_target(Path::new(r"C:\Fixtures\Program Files\Argus"), &roots, false),
            Some(Rejection::OtherInstallation)
        );
        assert_eq!(
            reject_target(
                Path::new(r"C:\Fixtures\Program Files\Argus\nested"),
                &roots,
                false
            ),
            Some(Rejection::OtherInstallation)
        );
        assert_eq!(
            reject_target(Path::new(r"C:\Fixtures\Program Files"), &roots, false),
            Some(Rejection::OtherInstallation)
        );
        assert_eq!(
            reject_target(
                Path::new(r"C:\Fixtures\Program Files\Argus Nexus Privileged\child"),
                &roots,
                false
            ),
            Some(Rejection::ProtectedPath)
        );
        assert_eq!(
            reject_target(Path::new(r"C:\Fixtures\Local"), &roots, false),
            Some(Rejection::ApplicationData)
        );
    }

    #[test]
    fn keeps_the_current_installation_and_boundary_siblings_distinct() {
        let roots = roots();
        assert_eq!(
            reject_target(
                Path::new(r"C:\Fixtures\Program Files\Argus Nexus"),
                &roots,
                false
            ),
            None
        );
        assert_eq!(
            reject_target(
                Path::new(r"C:\Fixtures\Program Files\Argus Nexus2"),
                &roots,
                false
            ),
            None
        );
        assert!(overlaps(
            Path::new(r"C:\Fixtures\Program Files\Argus"),
            Path::new(r"c:\fixtures\program files")
        ));
    }

    #[test]
    fn rejects_links_and_noncanonical_parent_segments() {
        let roots = roots();
        assert_eq!(
            reject_target(
                Path::new(r"C:\Fixtures\Program Files\Safe\..\Argus"),
                &roots,
                false
            ),
            Some(Rejection::InvalidPath)
        );
        assert_eq!(
            reject_target(Path::new(r"C:\Fixtures\Program Files\Safe"), &roots, true),
            Some(Rejection::ReparsePoint)
        );
    }
}
