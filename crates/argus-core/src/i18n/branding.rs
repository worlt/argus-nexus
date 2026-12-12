//! Build-selected catalog variables shared by the GUI, helpers and service.

use std::sync::OnceLock;

use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Branding {
    active_identity_source: String,
    product_name: String,
}

fn contract() -> &'static Branding {
    static CONTRACT: OnceLock<Branding> = OnceLock::new();
    CONTRACT.get_or_init(|| {
        serde_json::from_str(include_str!("../../../../resources/nexus-identity.json"))
            .expect("branding identity contract")
    })
}

pub(super) fn is_nexus() -> bool {
    match contract().active_identity_source.as_str() {
        "upstreamManifest" => false,
        "nexus" => true,
        _ => panic!("unsupported branding identity source"),
    }
}

pub(super) fn product() -> &'static str {
    static UPSTREAM: OnceLock<String> = OnceLock::new();
    if is_nexus() {
        &contract().product_name
    } else {
        UPSTREAM.get_or_init(|| {
            let manifest: serde_json::Value =
                serde_json::from_str(include_str!("../../../../resources/app.json"))
                    .expect("application manifest");
            manifest["productName"]
                .as_str()
                .expect("product name")
                .into()
        })
    }
}

pub(super) fn key_for(key: &str, nexus: bool) -> &str {
    match (nexus, key) {
        (true, "onboarding.update.body" | "settings.update.detail.source") => {
            "updater.channelUnconfigured"
        }
        (true, "sensorSetup.unsafeSetupPath") => "service.unsafePath",
        _ => key,
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn nexus_update_copy_uses_the_unconfigured_notice_only() {
        for key in ["onboarding.update.body", "settings.update.detail.source"] {
            assert_eq!(super::key_for(key, false), key);
            assert_eq!(super::key_for(key, true), "updater.channelUnconfigured");
        }
        for key in ["settings.about.links.github.title", "service.displayName"] {
            assert_eq!(super::key_for(key, true), key);
        }
        assert_eq!(
            super::key_for("sensorSetup.unsafeSetupPath", true),
            "service.unsafePath"
        );
    }
}
