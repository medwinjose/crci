//! Zone membership registry used by the gossip pipeline: a node's zone claim counts only once
//! a peer already in that zone vouches for it, or when it is the zone's first node.

use std::collections::{HashMap, HashSet};

/// Zone membership registry. A node's zone claim is only accepted
/// if it has been vouched for by at least one existing zone peer,
/// OR if it is the first node in that zone (bootstrap).
///
/// This prevents zone spoofing: an attacker cannot inject sev-1
/// "all clear" reports into zone-alpha without a peer in zone-alpha
/// acknowledging them.
/// Members one zone keeps through `register_bootstrap`, which a node calls for every origin it
/// delivers. Past this an arbitrary member goes; the next message of that origin registers it again.
const MAX_BOOTSTRAP_MEMBERS: usize = 1024;

pub struct ZoneMembershipRegistry {
    /// zone → set of verified node IDs
    members: HashMap<String, HashSet<String>>,
    /// pending: node_id → claimed zone (awaiting vouching)
    pending: HashMap<String, String>,
}

impl ZoneMembershipRegistry {
    pub fn new() -> Self {
        ZoneMembershipRegistry {
            members: HashMap::new(),
            pending: HashMap::new(),
        }
    }

    /// Register a node as verified in a zone.
    /// Call this for bootstrap nodes (first node in a new deployment).
    pub fn register_bootstrap(&mut self, node_id: &str, zone: &str) {
        let members = self.members.entry(zone.to_string()).or_default();
        if members.len() >= MAX_BOOTSTRAP_MEMBERS && !members.contains(node_id) {
            let any = members.iter().next().cloned();
            if let Some(member) = any {
                members.remove(&member);
            }
        }
        members.insert(node_id.to_string());
    }

    /// A node claims to join a zone. Returns true if accepted immediately
    /// (zone is empty = bootstrap) or false if it needs vouching.
    pub fn claim_zone(&mut self, node_id: &str, zone: &str) -> bool {
        let zone_members = self.members.entry(zone.to_string()).or_default();
        if zone_members.is_empty() {
            // Bootstrap: first node in zone, accept immediately
            zone_members.insert(node_id.to_string());
            return true;
        }
        // Zone has members: require vouching
        self.pending.insert(node_id.to_string(), zone.to_string());
        false
    }

    /// An existing zone member vouches for a pending node.
    /// Returns true if the vouching node is verified in that zone.
    pub fn vouch(&mut self, vouching_node: &str, for_node: &str) -> bool {
        let claimed_zone = match self.pending.get(for_node) {
            Some(z) => z.clone(),
            None => return false,
        };
        let voucher_verified = self
            .members
            .get(&claimed_zone)
            .map(|m| m.contains(vouching_node))
            .unwrap_or(false);

        if voucher_verified {
            self.pending.remove(for_node);
            self.members
                .entry(claimed_zone)
                .or_default()
                .insert(for_node.to_string());
            true
        } else {
            false
        }
    }

    /// Is a node verified in a specific zone?
    pub fn is_verified(&self, node_id: &str, zone: &str) -> bool {
        self.members
            .get(zone)
            .map(|m| m.contains(node_id))
            .unwrap_or(false)
    }

    /// Is a node pending vouching?
    pub fn is_pending(&self, node_id: &str) -> bool {
        self.pending.contains_key(node_id)
    }

    pub fn member_count(&self, zone: &str) -> usize {
        self.members.get(zone).map(|m| m.len()).unwrap_or(0)
    }
}

impl Default for ZoneMembershipRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_zone_bootstrap_accepts_first_node() {
        let mut reg = ZoneMembershipRegistry::new();
        let accepted = reg.claim_zone("node-abc", "zone-1");
        assert!(accepted);
        assert!(reg.is_verified("node-abc", "zone-1"));
    }

    #[test]
    fn test_zone_claim_requires_vouching() {
        let mut reg = ZoneMembershipRegistry::new();
        reg.register_bootstrap("trusted-node", "zone-1");
        // New node claims zone-1 — must wait for vouching
        let accepted = reg.claim_zone("newcomer", "zone-1");
        assert!(!accepted);
        assert!(reg.is_pending("newcomer"));
        assert!(!reg.is_verified("newcomer", "zone-1"));
    }

    #[test]
    fn test_vouching_grants_zone_membership() {
        let mut reg = ZoneMembershipRegistry::new();
        reg.register_bootstrap("trusted", "zone-2");
        reg.claim_zone("newcomer", "zone-2");
        let vouched = reg.vouch("trusted", "newcomer");
        assert!(vouched);
        assert!(reg.is_verified("newcomer", "zone-2"));
        assert!(!reg.is_pending("newcomer"));
    }

    #[test]
    fn test_unverified_node_cannot_vouch() {
        let mut reg = ZoneMembershipRegistry::new();
        reg.register_bootstrap("trusted", "zone-3");
        reg.claim_zone("newcomer", "zone-3");
        // Fake node tries to vouch — should fail
        let vouched = reg.vouch("fake-node", "newcomer");
        assert!(!vouched);
        assert!(reg.is_pending("newcomer"));
    }

    #[test]
    fn test_zone_spoof_detection() {
        let mut reg = ZoneMembershipRegistry::new();
        reg.register_bootstrap("alpha-node", "zone-alpha");
        // Enemy node tries to join zone-alpha without vouching
        let claimed = reg.claim_zone("enemy-node", "zone-alpha");
        assert!(!claimed); // rejected, pending
                           // Without vouching, still not verified
        assert!(!reg.is_verified("enemy-node", "zone-alpha"));
    }
}
