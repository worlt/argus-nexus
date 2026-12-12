import assert from "node:assert/strict";

export const assertionFiles = [
  "crates/argus-app/src/config.rs", "crates/argus-app/src/nexus_identity.rs",
  "crates/argus-app/src/nexus_history.rs", "src-gpui/src/shell/taskbar/identity.rs",
  "src-gpui/tests/app_resource_metadata.rs", "scripts/tests/nexus-identity.test.mjs",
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
  return result;
}
