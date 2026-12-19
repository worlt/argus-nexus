//! Optional public links for a Nexus build, separate from Argus source metadata.

use std::sync::OnceLock;

use serde::Deserialize;

pub const UPSTREAM_REPOSITORY: &str = "https://github.com/Ray-lea/Argus";

static CONFIGURED: OnceLock<PublicLinks> = OnceLock::new();

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct PublicLinks {
    pub homepage: Option<String>,
    pub download: Option<String>,
    pub release_tag_base: Option<String>,
    pub latest_release: Option<String>,
    pub releases: Option<String>,
    pub repository: Option<String>,
    pub issues: Option<String>,
    pub discussions: Option<String>,
    pub changelog: Option<String>,
    pub guide: Option<String>,
    pub ai_access_guide: Option<String>,
    pub community: Option<String>,
    pub channel: Option<String>,
}

impl PublicLinks {
    /// Returns a configured web URL only when it is an absolute HTTPS URL.
    pub fn get(&self, name: &str) -> Option<&str> {
        let value = match name {
            "homepage" => self.homepage.as_deref(),
            "download" => self.download.as_deref(),
            "releaseTagBase" => self.release_tag_base.as_deref(),
            "latestRelease" => self.latest_release.as_deref(),
            "releases" => self.releases.as_deref(),
            "repository" => self.repository.as_deref(),
            "issues" => self.issues.as_deref(),
            "discussions" => self.discussions.as_deref(),
            "changelog" => self.changelog.as_deref(),
            "guide" => self.guide.as_deref(),
            "aiAccessGuide" => self.ai_access_guide.as_deref(),
            "community" => self.community.as_deref(),
            "channel" => self.channel.as_deref(),
            _ => None,
        }?;

        is_https_url(value).then_some(value)
    }

    /// A named About-page route. Each destination is configured explicitly.
    pub fn project_page(&self, page: &str) -> Option<&str> {
        let name = match page {
            "download" => "download",
            "changelog" => "changelog",
            "guide" => "guide",
            "aiAccess" => "aiAccessGuide",
            "issues" => "issues",
            "discussions" => "discussions",
            "releases" => "releases",
            _ => return None,
        };
        self.get(name)
    }

    /// A versioned release URL built only from its configured Nexus route.
    pub fn release_page(&self, version: &str) -> Option<String> {
        let base = self.get("releaseTagBase")?;
        if version.is_empty()
            || !version
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b".+-".contains(&byte))
        {
            return None;
        }
        let base = base.trim_end_matches('/');
        if base.ends_with("/releases/tag") && !version.starts_with('v') {
            return Some(format!("{base}/v{version}"));
        }

        Some(format!("{base}/{version}"))
    }

    pub fn has_any(&self) -> bool {
        [
            "homepage",
            "download",
            "releaseTagBase",
            "latestRelease",
            "releases",
            "repository",
            "issues",
            "discussions",
            "changelog",
            "guide",
            "aiAccessGuide",
            "community",
            "channel",
        ]
        .into_iter()
        .any(|name| self.get(name).is_some())
    }
}

pub fn configured() -> &'static PublicLinks {
    CONFIGURED.get_or_init(|| {
        serde_json::from_str(include_str!("../../../resources/nexus-public-links.json"))
            .unwrap_or_default()
    })
}

pub(crate) fn is_https_url(value: &str) -> bool {
    if value
        .bytes()
        .any(|byte| byte.is_ascii_control() || byte.is_ascii_whitespace() || byte == b'\\')
    {
        return false;
    }

    let Ok(url) = url::Url::parse(value) else {
        return false;
    };

    url.scheme() == "https"
        && url.host_str().is_some()
        && url.username().is_empty()
        && url.password().is_none()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_checked_in_nexus_links_point_to_the_nexus_repository_and_releases() {
        assert_eq!(
            configured().get("repository"),
            Some("https://github.com/worlt/argus-nexus")
        );
        assert_eq!(
            configured().get("releases"),
            Some("https://github.com/worlt/argus-nexus/releases")
        );
        assert_eq!(
            configured().get("latestRelease"),
            Some("https://github.com/worlt/argus-nexus/releases/latest")
        );
        assert_eq!(
            configured().project_page("download"),
            Some("https://github.com/worlt/argus-nexus/releases")
        );
        assert_eq!(
            configured().release_page("0.8.1").as_deref(),
            Some("https://github.com/worlt/argus-nexus/releases/tag/v0.8.1")
        );
        assert_eq!(
            configured().release_page("v0.8.1").as_deref(),
            Some("https://github.com/worlt/argus-nexus/releases/tag/v0.8.1")
        );
        assert!(configured().get("community").is_none());
        assert!(configured().get("channel").is_none());
        assert!(configured().get("homepage").is_none());
    }

    #[test]
    fn configured_routes_are_explicit_and_https_only() {
        let links = PublicLinks {
            repository: Some("https://nexus.example/project".into()),
            issues: Some("https://code.example/nexus/issues".into()),
            homepage: Some("http://nexus.example".into()),
            ..PublicLinks::default()
        };

        assert_eq!(
            links.get("repository"),
            Some("https://nexus.example/project")
        );
        assert_eq!(
            links.project_page("issues"),
            Some("https://code.example/nexus/issues")
        );
        assert!(links.get("homepage").is_none());
        assert!(links.project_page("discussions").is_none());
        assert!(links.project_page("https://example.com").is_none());

        for invalid in [
            "http://nexus.example",
            "https://",
            "https://bad host/path",
            "https://user@nexus.example",
            "https://nexus.example:invalid",
            "https://nexus.example:65536",
        ] {
            let links = PublicLinks {
                homepage: Some(invalid.to_owned()),
                ..PublicLinks::default()
            };
            assert!(links.get("homepage").is_none(), "{invalid}");
        }
    }

    #[test]
    fn release_pages_use_only_the_configured_base_and_safe_version_segment() {
        let links = PublicLinks {
            release_tag_base: Some("https://code.example/nexus/releases/tag/".into()),
            ..PublicLinks::default()
        };

        assert_eq!(
            links.release_page("0.1.0-beta+4").as_deref(),
            Some("https://code.example/nexus/releases/tag/v0.1.0-beta+4")
        );
        assert_eq!(
            links.release_page("v0.1.0-beta+4").as_deref(),
            Some("https://code.example/nexus/releases/tag/v0.1.0-beta+4")
        );
        assert!(links.release_page("../latest").is_none());
    }
}
