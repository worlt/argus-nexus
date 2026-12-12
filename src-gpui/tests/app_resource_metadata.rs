#[path = "../../build-support/app-resource-metadata.rs"]
mod metadata;

use serde_json::{Value, json};

fn manifest() -> Value {
    serde_json::from_str(include_str!("../../resources/app.json")).unwrap()
}

fn identity() -> Value {
    serde_json::from_str(include_str!("../../resources/nexus-identity.json")).unwrap()
}

#[test]
fn upstream_fields_remain_from_manifest() {
    let manifest = manifest();
    let mut identity = identity();
    identity["activeIdentitySource"] = json!("upstreamManifest");
    identity["productName"] = json!("Contoso Preview");
    identity["publisher"] = json!("Contoso Preview contributors");
    let selected = metadata::select(&manifest, &identity);
    assert_eq!(
        selected.product_name,
        manifest["productName"].as_str().unwrap()
    );
    assert_eq!(selected.publisher, manifest["publisher"].as_str().unwrap());
    assert_eq!(selected.copyright, manifest["copyright"].as_str().unwrap());
}

#[test]
fn nexus_fields_follow_contract_and_keep_upstream_copyright() {
    let manifest = manifest();
    let mut identity = identity();
    identity["activeIdentitySource"] = json!("nexus");
    identity["copyright"] = json!("must not replace upstream attribution");
    let selected = metadata::select(&manifest, &identity);
    assert_eq!(
        selected.product_name,
        identity["productName"].as_str().unwrap()
    );
    assert_eq!(selected.publisher, identity["publisher"].as_str().unwrap());
    assert_eq!(selected.copyright, manifest["copyright"].as_str().unwrap());
}

#[test]
fn current_contract_keeps_upstream_resources() {
    let manifest = manifest();
    let identity = identity();
    assert_eq!(identity["activeIdentitySource"], "upstreamManifest");
    let selected = metadata::select(&manifest, &identity);
    assert_eq!(
        selected.product_name,
        manifest["productName"].as_str().unwrap()
    );
    assert_eq!(selected.publisher, manifest["publisher"].as_str().unwrap());
}

#[test]
#[should_panic(expected = "unsupported application resource identity source")]
fn unknown_source_is_rejected() {
    let mut identity = identity();
    identity["activeIdentitySource"] = json!("unknown");
    metadata::select(&manifest(), &identity);
}

#[test]
#[should_panic(expected = "unsupported identity schema")]
fn unknown_schema_is_rejected() {
    let mut identity = identity();
    identity["schemaVersion"] = json!(2);
    metadata::select(&manifest(), &identity);
}
