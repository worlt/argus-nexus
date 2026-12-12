//! Product fields for the native executable; versioning stays with build-version.

use serde_json::Value;

pub struct Metadata<'a> {
    pub product_name: &'a str,
    pub publisher: &'a str,
    pub copyright: &'a str,
}

pub fn select<'a>(manifest: &'a Value, identity: &'a Value) -> Metadata<'a> {
    assert_eq!(
        identity["schemaVersion"].as_u64(),
        Some(1),
        "unsupported identity schema"
    );
    let product = match identity["activeIdentitySource"].as_str() {
        Some("upstreamManifest") => manifest,
        Some("nexus") => identity,
        _ => panic!("unsupported application resource identity source"),
    };
    Metadata {
        product_name: product["productName"]
            .as_str()
            .expect("resource product name"),
        publisher: product["publisher"].as_str().expect("resource publisher"),
        copyright: manifest["copyright"].as_str().expect("upstream copyright"),
    }
}
