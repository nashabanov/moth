//! Generation-scoped ownership on the privileged side of a tunnel session.

use crate::lifecycle::Generation;
use std::collections::BTreeSet;
use uuid::Uuid;

/// The helper assigns an incarnation to each admitted daemon connection.
/// Peer identity must be authenticated before admission.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Owner {
    connection: Uuid,
    generation: Generation,
}

impl Owner {
    pub fn new(connection: Uuid, generation: Generation) -> Self {
        Self {
            connection,
            generation,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Asset {
    Interface,
    Routes,
    Resolver,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Preparing,
    HandedOff,
    Committing,
    Ready,
    Draining,
}

/// Observations collected after a successful route and resolver commit.
#[derive(Clone, Copy)]
pub struct ForwardingChecks {
    pub ipv4: bool,
    pub ipv6: bool,
    pub system_dns: bool,
}

struct Session {
    owner: Owner,
    stage: Stage,
    outstanding: BTreeSet<Asset>,
}

#[derive(Default)]
pub struct Tunnel {
    session: Option<Session>,
}

impl Tunnel {
    /// Record the acquisition intent before opening the interface.
    pub fn admit(&mut self, owner: Owner) -> bool {
        if self.session.is_some() {
            return false;
        }
        self.session = Some(Session {
            owner,
            stage: Stage::Preparing,
            outstanding: BTreeSet::from([Asset::Interface]),
        });
        true
    }

    fn owned(&mut self, owner: Owner) -> Option<&mut Session> {
        self.session.as_mut().filter(|s| s.owner == owner)
    }

    /// Reserve the one descriptor delivery. An ambiguous send must drain.
    pub fn handoff(&mut self, owner: Owner) -> bool {
        let Some(s) = self.owned(owner).filter(|s| s.stage == Stage::Preparing) else {
            return false;
        };
        s.stage = Stage::HandedOff;
        true
    }

    /// Called after outer-path verification, before mutating routes or DNS.
    pub fn begin_commit(&mut self, owner: Owner) -> bool {
        let Some(s) = self.owned(owner).filter(|s| s.stage == Stage::HandedOff) else {
            return false;
        };
        s.outstanding.extend([Asset::Routes, Asset::Resolver]);
        s.stage = Stage::Committing;
        true
    }

    /// Consume the combined outcome of commit and post-commit forwarding probes.
    pub fn verified(&mut self, owner: Owner, checks: ForwardingChecks) -> bool {
        let Some(s) = self.owned(owner).filter(|s| s.stage == Stage::Committing) else {
            return false;
        };
        s.stage = if checks.ipv4 && checks.ipv6 && checks.system_dns {
            Stage::Ready
        } else {
            Stage::Draining
        };
        true
    }

    pub fn ready(&self) -> bool {
        self.session
            .as_ref()
            .is_some_and(|s| s.stage == Stage::Ready)
    }

    pub fn drain(&mut self, owner: Owner) -> bool {
        let Some(s) = self.owned(owner) else {
            return false;
        };
        s.stage = Stage::Draining;
        true
    }

    pub fn outstanding(&self) -> impl Iterator<Item = Asset> + '_ {
        self.session
            .iter()
            .flat_map(|s| s.outstanding.iter().copied())
    }

    /// Call only after reconciliation confirms release or absence. An effect
    /// failure leaves the asset outstanding for the next release attempt.
    pub fn released(&mut self, owner: Owner, asset: Asset) -> bool {
        let Some(s) = self.owned(owner).filter(|s| s.stage == Stage::Draining) else {
            return false;
        };
        let removed = s.outstanding.remove(&asset);
        if s.outstanding.is_empty() {
            self.session = None;
        }
        removed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn owner(connection: u128) -> Owner {
        Owner::new(uuid::Uuid::from_u128(connection), Generation::default())
    }

    #[test]
    fn handoff_and_commit_require_the_live_connection_and_generation() {
        let first = owner(1);
        let restarted = owner(2);
        let mut tunnel = Tunnel::default();
        assert!(tunnel.admit(first));
        assert!(!tunnel.admit(restarted));
        assert!(!tunnel.handoff(restarted));
        assert!(!tunnel.begin_commit(first));
        assert!(tunnel.handoff(first));
        assert!(!tunnel.handoff(first));
        assert!(!tunnel.begin_commit(restarted));
        assert!(tunnel.drain(first));
        assert!(!tunnel.begin_commit(first));
        assert!(tunnel.released(first, Asset::Interface));
        assert!(tunnel.admit(restarted));
        assert!(!tunnel.handoff(first));
    }

    #[test]
    fn failed_verification_retains_each_outstanding_release() {
        let active = owner(1);
        let mut tunnel = Tunnel::default();
        assert!(tunnel.admit(active));
        assert!(tunnel.handoff(active));
        assert!(tunnel.begin_commit(active));
        assert!(!tunnel.ready());
        assert!(tunnel.verified(
            active,
            ForwardingChecks {
                ipv4: true,
                ipv6: true,
                system_dns: false
            }
        ));
        assert!(!tunnel.ready());
        assert!(!tunnel.verified(
            active,
            ForwardingChecks {
                ipv4: true,
                ipv6: true,
                system_dns: true
            }
        ));
        assert!(tunnel.released(active, Asset::Routes));
        assert_eq!(
            tunnel.outstanding().collect::<Vec<_>>(),
            [Asset::Interface, Asset::Resolver]
        );
        assert!(!tunnel.released(owner(2), Asset::Resolver));
        assert!(!tunnel.admit(owner(2)));
        assert!(tunnel.released(active, Asset::Resolver));
        assert!(tunnel.released(active, Asset::Interface));
        assert!(tunnel.admit(owner(2)));
    }
}
