//! Runtime wiring for Nexus-owned active-history directories.
use std::io;

use argus_core::history::NexusHistoryOwner;

use crate::nexus_identity::{self, ActiveIdentitySource, NexusIdentity};

pub fn configure_owner(identifier: &str) -> io::Result<()> {
    if let Some(owner) = active_owner(identifier)? {
        argus_core::history::activate_nexus_history_owner(owner)?;
    }
    Ok(())
}

pub fn active_owner(identifier: &str) -> io::Result<Option<NexusHistoryOwner>> {
    if nexus_identity::active_source() != ActiveIdentitySource::Nexus {
        return Ok(None);
    }
    let identity = nexus_identity::profile_for_identifier(identifier).ok_or_else(invalid)?;
    owner_for_identity(&identity).map(Some)
}

fn owner_for_identity(identity: &NexusIdentity) -> io::Result<NexusHistoryOwner> {
    NexusHistoryOwner::new(nexus_identity::formal_identifier(), identity.identifier())
}

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        "invalid Nexus history identity",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nexus_history_owner_matches_active_identity() {
        assert_eq!(nexus_identity::active_source(), ActiveIdentitySource::Nexus);
        assert!(active_owner("dev.argus.taskmanager").is_err());
        let owner = active_owner("dev.worlt.argusnexus.test.history-owner")
            .unwrap()
            .unwrap();
        assert_eq!(owner.product_id(), "dev.worlt.argusnexus");
        assert_eq!(
            owner.instance_id(),
            "dev.worlt.argusnexus.test.history-owner"
        );
    }

    #[test]
    fn nexus_owner_uses_the_complete_product_and_instance_ids() {
        let formal = nexus_identity::formal_profile();
        let formal_owner = owner_for_identity(&formal).unwrap();
        assert_eq!(formal_owner.product_id(), "dev.worlt.argusnexus");
        assert_eq!(formal_owner.instance_id(), "dev.worlt.argusnexus");

        let test = nexus_identity::test_profile("fixture-1").unwrap();
        let test_owner = owner_for_identity(&test).unwrap();
        assert_eq!(test_owner.product_id(), "dev.worlt.argusnexus");
        assert_eq!(
            test_owner.instance_id(),
            "dev.worlt.argusnexus.test.fixture-1"
        );
        assert_ne!(formal_owner, test_owner);
    }
}
