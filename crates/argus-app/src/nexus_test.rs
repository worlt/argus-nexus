//! Test startup boundary shared by the native host and its owned-child probe.
//! Call before dispatching maintenance helpers or touching application data.

/// Explicit test startup was requested, including an incomplete fixture option.
pub fn requested(args: &[String]) -> bool {
    args.iter()
        .any(|arg| matches!(arg.as_str(), "--test" | "--fixture"))
}

/// Returns the one validated identifier, allowing only test launch options.
/// Helper modes are intentionally absent, regardless of compilation profile.
pub fn identifier(args: &[String]) -> Option<&str> {
    identifier_for_product(args, crate::config::identifier())
}

/// Detects a product-owned test identifier even when the explicit test switch
/// is missing, so helper dispatch cannot run before the startup guard.
pub fn contains_test_identifier(args: &[String]) -> bool {
    args.windows(2).any(|pair| {
        pair[0] == "--identifier"
            && crate::nexus_identity::test_identifier_is_valid(
                &pair[1],
                crate::config::identifier(),
            )
    })
}

fn identifier_for_product<'a>(args: &'a [String], product: &str) -> Option<&'a str> {
    let mut identifier = None;
    let mut test = false;
    let mut explicit_test = false;
    let mut options = args.iter();
    while let Some(option) = options.next() {
        match option.as_str() {
            "--test" if !explicit_test => {
                explicit_test = true;
                test = true;
            }
            "--identifier" if identifier.is_none() => {
                identifier = Some(options.next()?.as_str());
            }
            "--fixture" | "--page" | "--stop-after" | "--width" | "--height" => {
                let value = options.next()?;
                if value.starts_with("--") {
                    return None;
                }
                if option == "--fixture" {
                    test = true;
                }
            }
            "--hidden" | "--control-stdin" | "--startup-trace" | "--opaque-window" => {}
            _ => return None,
        }
    }
    identifier.filter(|id| test && crate::nexus_identity::test_identifier_is_valid(id, product))
}

/// The only helper allowed together with test arguments is the read-only build
/// query. Keep its exact shape in sync with the packaging caller.
pub fn build_info_query(args: &[String]) -> bool {
    if args.len() == 1 && args[0] == "--argus-build-info" {
        return true;
    }
    matches!(args, [mode, hidden, test, flag, _]
        if mode == "--argus-build-info" && hidden == "--hidden"
            && test == "--test" && flag == "--identifier")
        && identifier(&args[1..]).is_some()
}

#[cfg(test)]
mod tests {
    use super::{
        build_info_query, contains_test_identifier, identifier, identifier_for_product, requested,
    };

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|s| (*s).into()).collect()
    }

    #[test]
    fn test_launch_requires_the_complete_current_product_profile() {
        for product in [
            "dev.argus.taskmanager",
            "dev.worlt.argusnexus",
            "dev.contoso.monitor",
        ] {
            let valid = format!("{product}.test.fixture-1");
            let launch = args(&["--hidden", "--test", "--identifier", &valid]);
            assert_eq!(
                identifier_for_product(&launch, product),
                Some(valid.as_str())
            );
            for invalid in [
                product.to_owned(),
                format!("{product}.devbuild.0123456789ab"),
                format!("{product}.test"),
                format!("{product}.test."),
                format!("{product}.test..fixture"),
                format!("{product}.test.Fixture"),
                format!("{product}.test.fixture/escape"),
                format!("{product}.test.{}", "a".repeat(128)),
                format!("{product}.testing.fixture"),
                "dev.other.product.test.fixture".into(),
            ] {
                assert!(
                    identifier_for_product(&args(&["--test", "--identifier", &invalid]), product)
                        .is_none()
                );
            }
            assert!(identifier_for_product(&args(&["--identifier", &valid]), product).is_none());
            assert!(
                identifier_for_product(
                    &args(&["--fixture", "fixture.json", "--identifier", &valid]),
                    product
                )
                .is_some()
            );
            assert!(
                identifier_for_product(
                    &args(&["--test", "--identifier", &valid, "--identifier", product]),
                    product
                )
                .is_none()
            );
        }
    }

    #[test]
    fn test_launch_refuses_maintenance_helpers_before_their_dispatch() {
        let id = format!("{}.test.boundary", crate::config::identifier());
        let launch = args(&["--hidden", "--test", "--identifier", &id]);
        assert!(identifier(&launch).is_some());
        for helper in [
            "--argus-service",
            "--argus-service-manage",
            "--argus-service-remove",
            "--argus-nexus-uninstall-prepare",
            "--argus-nexus-data-remove",
            "--argus-service-refresh",
            "--argus-admin-run",
            "--argus-admin-manage",
            "--argus-admin-refresh",
            "--argus-admin-remove",
            "--argus-admin-handoff",
            "--argus-launch",
            "--argus-run-task-elevated",
            "--argus-taskmgr",
            "--argus-refresh-icons",
            "--argus-launch-installed",
            "--mcp",
            "--unknown-maintenance",
        ] {
            let mut before = vec![helper.to_owned()];
            before.extend(launch.clone());
            let mut after = launch.clone();
            after.push(helper.to_owned());
            assert!(identifier(&before).is_none(), "{helper}");
            assert!(identifier(&after).is_none(), "{helper}");
        }
        assert!(requested(&args(&["--fixture"])));
        assert!(contains_test_identifier(&args(&[
            "--argus-service",
            "--identifier",
            &id,
        ])));
        assert!(
            identifier_for_product(&args(&["--identifier", &id]), crate::config::identifier())
                .is_none()
        );
    }

    #[test]
    fn test_build_query_has_one_exact_safe_shape() {
        let id = format!("{}.test.query", crate::config::identifier());
        let query = args(&[
            "--argus-build-info",
            "--hidden",
            "--test",
            "--identifier",
            &id,
        ]);
        assert!(build_info_query(&query));
        let mut extra = query.clone();
        extra.push("--argus-refresh-icons".into());
        assert!(!build_info_query(&extra));
        assert!(!build_info_query(&args(&[
            "--argus-build-info",
            "--hidden",
            "--test",
            "--identifier",
            crate::config::identifier()
        ])));
    }
}
