import assert from "node:assert/strict";

export const assertionFiles = [
  "crates/argus-app/src/config.rs", "crates/argus-app/src/nexus_identity.rs",
  "crates/argus-app/src/nexus_history.rs", "src-gpui/src/shell/taskbar/identity.rs",
  "src-gpui/tests/app_resource_metadata.rs", "scripts/tests/nexus-identity.test.mjs",
  "crates/argus-app/src/settings.rs",
  "src-gpui/src/updater/gate_tests.rs", "src-gpui/src/update_signature.rs",
  "src-gpui/src/updater.rs",
];

// Produce prospective contents only; never mutate a checkout or its contract.
export function experimentalAssertions(sources) {
  const result = new Map(sources);
  function block(file, name, transform) {
    const text = result.get(file);
    const start = text.indexOf(name);
    assert(start >= 0 && text.indexOf(name, start + name.length) < 0, "G6 assertion source changed");
    const end = text.indexOf(file.endsWith(".rs") ? "\n    #[test]" : "\ntest(", start + name.length);
    const stop = end < 0 ? text.length : end;
    result.set(file, text.slice(0, start) + transform(text.slice(start, stop)) + text.slice(stop));
  }
  function replace(text, from, to) {
    assert(text.includes(from), "G6 assertion expectation changed; review recipe: " + from);
    return text.replaceAll(from, to);
  }
  block(assertionFiles[0], "fn active_metadata_stays_on_the_upstream_manifest_until_identity_activation()", (text) => {
    for (const [from, to] of [
      ["active_metadata_stays_on_the_upstream_manifest_until_identity_activation", "g6_active_metadata_matches_nexus_experiment"],
      ['"Argus"', '"Argus Nexus"'], ['"dev.argus.taskmanager"', '"dev.worlt.argusnexus"'],
      ['super::automation_pipe_prefix(), "Argus Nexus"', 'super::automation_pipe_prefix(), "ArgusNexus"'],
      ['"argus"', '"argus-nexus"'], ['"Argus-installer"', '"Argus-Nexus-installer"'],
      ["ActiveIdentitySource::UpstreamManifest", "ActiveIdentitySource::Nexus"],
    ]) text = replace(text, from, to);
    return text;
  });
  block(assertionFiles[1], "fn the_upstream_identity_remains_active_and_nexus_profiles_are_unactivated()", (text) =>
    replace(replace(text, "the_upstream_identity_remains_active_and_nexus_profiles_are_unactivated", "g6_nexus_identity_is_active"), "ActiveIdentitySource::UpstreamManifest", "ActiveIdentitySource::Nexus"));
  block(assertionFiles[2], "fn upstream_identity_does_not_activate_nexus_history_ownership()", (text) => {
    text = replace(text, "upstream_identity_does_not_activate_nexus_history_ownership", "g6_nexus_history_owner_matches_compiled_identity");
    text = replace(text, "ActiveIdentitySource::UpstreamManifest", "ActiveIdentitySource::Nexus");
    return replace(text, 'assert!(active_owner("dev.argus.taskmanager").unwrap().is_none());\n        configure_owner("dev.argus.taskmanager").unwrap();', 'assert!(active_owner("dev.argus.taskmanager").is_err());\n        let owner = active_owner("dev.worlt.argusnexus.test.g6-owner").unwrap().unwrap();\n        assert_eq!(owner.product_id(), "dev.worlt.argusnexus");\n        assert_eq!(owner.instance_id(), "dev.worlt.argusnexus.test.g6-owner");');
  });
  block(assertionFiles[3], "fn taskbar_active_classes_remain_upstream_until_activation()", (text) =>
    replace(replace(replace(text, "taskbar_active_classes_remain_upstream_until_activation", "g6_taskbar_active_classes_match_nexus"), "ActiveIdentitySource::UpstreamManifest", "ActiveIdentitySource::Nexus"), '"Argus"', '"Argus Nexus"'));
  // Integration tests have no indentation before the next test attribute.
  const file = assertionFiles[4];
  const original = result.get(file);
  const start = original.indexOf("fn current_contract_keeps_upstream_resources()");
  const end = original.indexOf("\n#[test]", start);
  assert(start >= 0 && end > start);
  let resource = original.slice(start, end);
  for (const [from, to] of [["current_contract_keeps_upstream_resources", "g6_current_contract_selects_nexus_resources"], ['"upstreamManifest"', '"nexus"'], ['manifest["productName"]', 'identity["productName"]'], ['manifest["publisher"]', 'identity["publisher"]']]) resource = replace(resource, from, to);
  result.set(file, original.slice(0, start) + resource + original.slice(end));
  block(assertionFiles[5], 'test("the active product stays on the upstream manifest while Nexus remains separate"', (text) => {
    for (const [from, to] of [["the active product stays on the upstream manifest while Nexus remains separate", "G6 active product matches Nexus experiment"], ['"upstreamManifest"', '"nexus"'], ['"upstream"', '"nexus"'], ['activeIdentity().identifier, upstream.identifier', 'activeIdentity().identifier, contract.formalIdentifier'], ['activeIdentity().productName, upstream.productName', 'activeIdentity().productName, contract.productName']]) text = replace(text, from, to);
    return text;
  });
  block(assertionFiles[5], 'test("installer metadata follows the active identity without enabling Nexus"', (text) => {
    for (const [from, to] of [["installer metadata follows the active identity without enabling Nexus", "G6 installer metadata matches Nexus experiment"], ['"upstreamManifest"', '"nexus"'], ['"upstream"', '"nexus"'], ['manifest.productName', 'contract.productName'], ['manifest.publisher', 'contract.publisher'], ['Argus$/u', 'Argus Nexus$/u']]) text = replace(text, from, to);
    return text;
  });
  block(assertionFiles[6], "fn a_cleared_hotkey_reads_as_turned_off()", (text) =>
    replace(text, "assert!(settings.hotkey_enabled);", "assert!(!settings.hotkey_enabled);"));
  block(assertionFiles[6], "fn hotkey_default_follows_product_identity_without_changing_the_active_one()", (text) => {
    text = replace(text, "hotkey_default_follows_product_identity_without_changing_the_active_one", "g6_missing_hotkey_uses_compiled_nexus_default");
    text = replace(text, "assert!(missing.hotkey_enabled);", "assert!(!missing.hotkey_enabled);");
    return replace(text, "crate::nexus_identity::active_source(), UpstreamManifest", "crate::nexus_identity::active_source(), Nexus");
  });
  block(assertionFiles[6], "fn hotkey_choice_survives_settings_store_save_and_reload()", (text) =>
    replace(text, "assert!(store.get().hotkey_enabled);", "assert!(!store.get().hotkey_enabled);"));
  block(assertionFiles[7], "fn distribution_disables_release_and_development_builds_with_existing_keys()", (text) =>
    replace(text, 'super::init_updates("dev.argus.taskmanager.test.update-gate", false)', 'super::init_updates("dev.worlt.argusnexus.test.update-gate", false)'));
  block(assertionFiles[8], "fn nexus_identity_does_not_trust_upstream_update_keys()", (text) =>
    replace(text, "let keys = TrustedKeys::for_identity(", "let embedded = TrustedKeys::embedded();\n        assert!(embedded.minisign.is_empty());\n        assert!(embedded.pq.is_empty());\n        assert!(!embedded.pq_required);\n        let keys = TrustedKeys::for_identity("));
  block(assertionFiles[9], "fn nexus_identity_has_no_upstream_release_fallback()", (text) =>
    replace(text, "let product = ReleaseProduct::for_identity(ActiveIdentitySource::Nexus);", 'assert!(file_name("9.9.9").is_none());\n        for route in [UpdateRoute::Direct, UpdateRoute::Proxy, UpdateRoute::Auto] {\n            assert!(sources(route, PROXY_PRESETS[0]).is_empty());\n        }\n        let product = ReleaseProduct::for_identity(ActiveIdentitySource::Nexus);'));
  return result;
}
