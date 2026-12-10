// SPDX-License-Identifier: MPL-2.0
//! In-memory policy for a future privileged handle broker.
//! No raw handle numbers, PIDs, OS duplication or IPC authentication here.
//! Callers MUST derive peer identity from an authenticated transport, hold the
//! broker's resource lease during OS duplication, and revoke real handles on
//! process exit. This is not itself a renderer sandbox.

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PeerId(u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ResourceId(u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct TicketId(u64);

impl ResourceId { pub fn wire_id(self) -> u64 { self.0 } }
impl TicketId { pub fn wire_id(self) -> u64 { self.0 } }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rights(u8);

impl Rights {
    pub const READ: Self = Self(1);
    pub const WRITE: Self = Self(2);
    pub const MAP_READ: Self = Self(4);
    pub const QUERY: Self = Self(8);

    pub const fn union(self, other: Self) -> Self { Self(self.0 | other.0) }
    fn nonempty_subset_of(self, other: Self) -> bool {
        self.0 != 0 && self.0 & !other.0 == 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    ReadOnlyFile,
    ReadOnlySection,
    PipeReadEnd,
    PipeWriteEnd,
}

impl ResourceKind {
    fn maximum_rights(self) -> Rights {
        match self {
            Self::ReadOnlyFile => Rights::READ.union(Rights::QUERY),
            Self::ReadOnlySection => Rights::MAP_READ.union(Rights::QUERY),
            Self::PipeReadEnd => Rights::READ,
            Self::PipeWriteEnd => Rights::WRITE,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Denial {
    UnknownPeer,
    UnknownResource,
    UnknownTicket,
    WrongOwner,
    WrongReceiver,
    InvalidRights,
    InvalidLifetime,
    Capacity,
    Expired,
}

#[derive(Clone, Copy, Debug)]
struct Resource {
    owner: PeerId,
    kind: ResourceKind,
    rights: Rights,
}

#[derive(Clone, Copy, Debug)]
struct Ticket {
    resource: ResourceId,
    sender: PeerId,
    receiver: PeerId,
    rights: Rights,
    expires: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Redeemed {
    pub resource: ResourceId,
    pub sender: PeerId,
    pub receiver: PeerId,
    pub kind: ResourceKind,
    pub rights: Rights,
}

const MAX_PEERS: usize = 128;
const MAX_RESOURCES: usize = 4096;
const MAX_TICKETS: usize = 1024;
const MAX_TTL: Duration = Duration::from_secs(10);

pub struct BrokerPolicy {
    next: u64,
    peers: BTreeSet<PeerId>,
    resources: BTreeMap<ResourceId, Resource>,
    tickets: BTreeMap<TicketId, Ticket>,
}

impl Default for BrokerPolicy {
    fn default() -> Self {
        Self { next: 1, peers: BTreeSet::new(), resources: BTreeMap::new(), tickets: BTreeMap::new() }
    }
}

impl BrokerPolicy {
    fn allocate(&mut self) -> Result<u64, Denial> {
        let id = self.next;
        self.next = self.next.checked_add(1).ok_or(Denial::Capacity)?;
        Ok(id)
    }

    /// Trusted launcher registration. Never construct this ID from a peer's PID.
    pub fn register_peer(&mut self) -> Result<PeerId, Denial> {
        if self.peers.len() >= MAX_PEERS { return Err(Denial::Capacity); }
        let id = PeerId(self.allocate()?);
        self.peers.insert(id);
        Ok(id)
    }

    /// Trusted broker only, after validating the actual broker-owned OS object,
    /// rights and resource scope. Renderers must not invoke this directly.
    pub fn register_resource(&mut self, owner: PeerId, kind: ResourceKind, rights: Rights)
        -> Result<ResourceId, Denial>
    {
        if !self.peers.contains(&owner) { return Err(Denial::UnknownPeer); }
        if !rights.nonempty_subset_of(kind.maximum_rights()) { return Err(Denial::InvalidRights); }
        if self.resources.len() >= MAX_RESOURCES { return Err(Denial::Capacity); }
        let id = ResourceId(self.allocate()?);
        self.resources.insert(id, Resource { owner, kind, rights });
        Ok(id)
    }

    /// Create one-use transfer authority for a specific authenticated sender,
    /// receiver, resource and subset of rights. The trusted broker must also
    /// check whether the IPC endpoint is allowed to transfer to this receiver.
    pub fn issue(&mut self, sender: PeerId, resource: ResourceId, receiver: PeerId,
                 rights: Rights, now: Instant, ttl: Duration) -> Result<TicketId, Denial> {
        self.tickets.retain(|_, ticket| ticket.expires > now);
        if !self.peers.contains(&sender) || !self.peers.contains(&receiver) {
            return Err(Denial::UnknownPeer);
        }
        let registered = self.resources.get(&resource).ok_or(Denial::UnknownResource)?;
        if registered.owner != sender { return Err(Denial::WrongOwner); }
        if !rights.nonempty_subset_of(registered.rights) { return Err(Denial::InvalidRights); }
        if ttl.is_zero() || ttl > MAX_TTL { return Err(Denial::InvalidLifetime); }
        let expires = now.checked_add(ttl).ok_or(Denial::InvalidLifetime)?;
        if self.tickets.len() >= MAX_TICKETS { return Err(Denial::Capacity); }
        let id = TicketId(self.allocate()?);
        self.tickets.insert(id, Ticket { resource, sender, receiver, rights, expires });
        Ok(id)
    }

    /// Consume authority once. Return broker-owned identity only; no raw handle.
    /// Actual duplication must occur under a live resource lease, without
    /// allowing revocation or process replacement between check and transfer.
    pub fn redeem(&mut self, receiver: PeerId, id: TicketId, now: Instant)
        -> Result<Redeemed, Denial>
    {
        if !self.peers.contains(&receiver) { return Err(Denial::UnknownPeer); }
        let ticket = *self.tickets.get(&id).ok_or(Denial::UnknownTicket)?;
        if ticket.receiver != receiver { return Err(Denial::WrongReceiver); }
        self.tickets.remove(&id);
        if ticket.expires <= now { return Err(Denial::Expired); }
        if !self.peers.contains(&ticket.sender) { return Err(Denial::UnknownPeer); }
        let resource = self.resources.get(&ticket.resource).ok_or(Denial::UnknownResource)?;
        if resource.owner != ticket.sender { return Err(Denial::WrongOwner); }
        if !ticket.rights.nonempty_subset_of(resource.rights) { return Err(Denial::InvalidRights); }
        Ok(Redeemed {
            resource: ticket.resource, sender: ticket.sender, receiver,
            kind: resource.kind, rights: ticket.rights,
        })
    }

    /// Invalidate all pending authority to this object. OS object revocation
    /// remains the responsibility of the privileged broker.
    pub fn revoke_resource(&mut self, resource: ResourceId) {
        self.resources.remove(&resource);
        self.tickets.retain(|_, ticket| ticket.resource != resource);
    }

    /// Process exit revokes pending tickets and resources. IDs are never reused.
    pub fn revoke_peer(&mut self, peer: PeerId) {
        self.peers.remove(&peer);
        self.resources.retain(|_, resource| resource.owner != peer);
        self.tickets.retain(|_, ticket| ticket.sender != peer && ticket.receiver != peer);
    }
}

/// Directed endpoint identity assigned by the privileged host. The wire
/// request cannot choose a peer, process ID, destination or endpoint.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RouteId(u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DispatchError {
    Policy(Denial),
    InvalidFrame,
    UnknownRoute,
    WrongEndpoint,
    WrongRoute,
}
impl From<Denial> for DispatchError {
    fn from(value: Denial) -> Self { Self::Policy(value) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BrokerCommand {
    Issue { resource: ResourceId, rights: Rights },
    Redeem { ticket: TicketId },
}

impl BrokerCommand {
    /// Exactly sixteen bytes: magic, version, opcode, rights, reserved,
    /// and one broker-assigned identifier. No attacker-controlled length,
    /// raw handle, target PID, filesystem path or destination identity.
    pub fn decode(frame: &[u8]) -> Result<Self, DispatchError> {
        if frame.len() != 16 || &frame[..4] != b"URNB" || frame[4] != 1 || frame[7] != 0 {
            return Err(DispatchError::InvalidFrame);
        }
        let id = u64::from_le_bytes(frame[8..].try_into().map_err(|_| DispatchError::InvalidFrame)?);
        if id == 0 { return Err(DispatchError::InvalidFrame); }
        match (frame[5], frame[6]) {
            (1, rights) if rights != 0 && rights & !0x0f == 0 =>
                Ok(Self::Issue { resource: ResourceId(id), rights: Rights(rights) }),
            (2, 0) => Ok(Self::Redeem { ticket: TicketId(id) }),
            _ => Err(DispatchError::InvalidFrame),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dispatch {
    Ticket(TicketId),
    /// Only for the privileged local broker, never serialize this as an
    /// OS handle. The caller still needs actual object and process leases.
    Transfer(Redeemed),
}

#[derive(Default)]
pub struct RoutedBroker {
    policy: BrokerPolicy,
    routes: BTreeMap<RouteId, (PeerId, PeerId)>,
    ticket_routes: BTreeMap<TicketId, RouteId>,
}

impl RoutedBroker {
    pub fn register_peer(&mut self) -> Result<PeerId, Denial> { self.policy.register_peer() }
    pub fn register_resource(&mut self, peer: PeerId, kind: ResourceKind, rights: Rights)
        -> Result<ResourceId, Denial> { self.policy.register_resource(peer, kind, rights) }

    /// Only the trusted host can create an endpoint route after authenticating
    /// both peer lifetimes. A renderer cannot open arbitrary peer routes.
    pub fn register_route(&mut self, sender: PeerId, receiver: PeerId) -> Result<RouteId, Denial> {
        if !self.policy.peers.contains(&sender) || !self.policy.peers.contains(&receiver) {
            return Err(Denial::UnknownPeer);
        }
        if self.routes.len() >= 512 || sender == receiver { return Err(Denial::Capacity); }
        let id = RouteId(self.policy.allocate()?);
        self.routes.insert(id, (sender, receiver));
        Ok(id)
    }

    /// The authenticated peer and route are supplied by the broker's transport
    /// object, NOT decoded from the frame. Decode and policy checks occur
    /// before any operating-system handle operation.
    pub fn dispatch(&mut self, peer: PeerId, route: RouteId, frame: &[u8], now: Instant)
        -> Result<Dispatch, DispatchError>
    {
        self.policy.tickets.retain(|_, ticket| ticket.expires > now);
        self.ticket_routes.retain(|ticket, _| self.policy.tickets.contains_key(ticket));
        let (sender, receiver) = *self.routes.get(&route).ok_or(DispatchError::UnknownRoute)?;
        match BrokerCommand::decode(frame)? {
            BrokerCommand::Issue { resource, rights } => {
                if peer != sender { return Err(DispatchError::WrongEndpoint); }
                let ticket = self.policy.issue(sender, resource, receiver, rights, now, MAX_TTL)?;
                self.ticket_routes.insert(ticket, route);
                Ok(Dispatch::Ticket(ticket))
            }
            BrokerCommand::Redeem { ticket } => {
                if peer != receiver { return Err(DispatchError::WrongEndpoint); }
                if self.ticket_routes.get(&ticket) != Some(&route) { return Err(DispatchError::WrongRoute); }
                self.ticket_routes.remove(&ticket);
                Ok(Dispatch::Transfer(self.policy.redeem(receiver, ticket, now)?))
            }
        }
    }

    pub fn revoke_route(&mut self, route: RouteId) {
        self.routes.remove(&route);
        self.ticket_routes.retain(|ticket, owner| {
            if *owner == route { self.policy.tickets.remove(ticket); false } else { true }
        });
    }

    pub fn revoke_peer(&mut self, peer: PeerId) {
        let routes: Vec<_> = self.routes.iter().filter(|(_, (a, b))| *a == peer || *b == peer)
            .map(|(route, _)| *route).collect();
        for route in routes { self.revoke_route(route); }
        self.policy.revoke_peer(peer);
        self.ticket_routes.retain(|ticket, _| self.policy.tickets.contains_key(ticket));
    }

    pub fn revoke_resource(&mut self, resource: ResourceId) {
        self.policy.revoke_resource(resource);
        self.ticket_routes.retain(|ticket, _| self.policy.tickets.contains_key(ticket));
    }
}

#[cfg(test)]
mod routed_tests {
    use super::*;
    fn frame(op: u8, rights: u8, id: u64) -> [u8; 16] {
        let mut result = [0; 16];
        result[..4].copy_from_slice(b"URNB");
        result[4] = 1; result[5] = op; result[6] = rights;
        result[8..].copy_from_slice(&id.to_le_bytes());
        result
    }

    #[test]
    fn rejects_malformed_frame_lengths_versions_and_rights() {
        let valid = frame(1, 1, 5);
        assert!(BrokerCommand::decode(&valid).is_ok());
        for i in 0..16 { assert_eq!(BrokerCommand::decode(&valid[..i]), Err(DispatchError::InvalidFrame)); }
        for invalid in [frame(0,0,1),frame(1,16,1),frame(2,1,1),frame(1,1,0)] {
            assert_eq!(BrokerCommand::decode(&invalid),Err(DispatchError::InvalidFrame));
        }
        let mut reserved = valid; reserved[7]=1;
        assert_eq!(BrokerCommand::decode(&reserved),Err(DispatchError::InvalidFrame));
    }

    #[test]
    fn ticket_is_bound_to_authenticated_peer_and_exact_route() {
        let mut broker = RoutedBroker::default();
        let a=broker.register_peer().unwrap(); let b=broker.register_peer().unwrap();
        let c=broker.register_peer().unwrap();
        let route=broker.register_route(a,b).unwrap();
        let other=broker.register_route(a,b).unwrap();
        let resource=broker.register_resource(a,ResourceKind::ReadOnlyFile,Rights::READ).unwrap();
        let now=Instant::now();
        let issue=frame(1,1,resource.0);
        assert_eq!(broker.dispatch(c,route,&issue,now),Err(DispatchError::WrongEndpoint));
        let Dispatch::Ticket(ticket)=broker.dispatch(a,route,&issue,now).unwrap() else { panic!("expected ticket"); };
        let redeem=frame(2,0,ticket.0);
        assert_eq!(broker.dispatch(b,other,&redeem,now),Err(DispatchError::WrongRoute));
        assert_eq!(broker.dispatch(a,route,&redeem,now),Err(DispatchError::WrongEndpoint));
        assert!(matches!(broker.dispatch(b,route,&redeem,now),Ok(Dispatch::Transfer(_))));
        assert_eq!(broker.dispatch(b,route,&redeem,now),Err(DispatchError::WrongRoute));
    }

    #[test]
    fn disconnect_revokes_endpoint_authority() {
        let mut broker=RoutedBroker::default();
        let a=broker.register_peer().unwrap();let b=broker.register_peer().unwrap();
        let route=broker.register_route(a,b).unwrap();
        let resource=broker.register_resource(a,ResourceKind::ReadOnlyFile,Rights::READ).unwrap();
        let now=Instant::now();
        let Dispatch::Ticket(ticket)=broker.dispatch(a,route,&frame(1,1,resource.0),now).unwrap() else { panic!("expected ticket"); };
        broker.revoke_peer(a);
        assert_eq!(broker.dispatch(b,route,&frame(2,0,ticket.0),now),Err(DispatchError::UnknownRoute));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_owner_can_issue_and_only_receiver_can_redeem_once() {
        let mut broker = BrokerPolicy::default();
        let a = broker.register_peer().unwrap();
        let b = broker.register_peer().unwrap();
        let c = broker.register_peer().unwrap();
        let now = Instant::now();
        let ttl = Duration::from_secs(1);
        let resource = broker.register_resource(a, ResourceKind::ReadOnlySection, Rights::MAP_READ).unwrap();
        assert_eq!(broker.issue(c, resource, b, Rights::MAP_READ, now, ttl), Err(Denial::WrongOwner));
        assert_eq!(broker.issue(a, resource, b, Rights::WRITE, now, ttl), Err(Denial::InvalidRights));
        let ticket = broker.issue(a, resource, b, Rights::MAP_READ, now, ttl).unwrap();
        assert_eq!(broker.redeem(c, ticket, now), Err(Denial::WrongReceiver));
        assert_eq!(broker.redeem(b, ticket, now).unwrap().resource, resource);
        assert_eq!(broker.redeem(b, ticket, now), Err(Denial::UnknownTicket));
    }

    #[test]
    fn expiry_and_revocation_cannot_be_bypassed_by_id_reuse() {
        let mut broker = BrokerPolicy::default();
        let a = broker.register_peer().unwrap();
        let b = broker.register_peer().unwrap();
        let now = Instant::now();
        let ttl = Duration::from_secs(1);
        let resource = broker.register_resource(a, ResourceKind::ReadOnlyFile, Rights::READ).unwrap();
        let ticket = broker.issue(a, resource, b, Rights::READ, now, ttl).unwrap();
        assert_eq!(broker.redeem(b, ticket, now + ttl), Err(Denial::Expired));
        let ticket = broker.issue(a, resource, b, Rights::READ, now, ttl).unwrap();
        broker.revoke_resource(resource);
        assert_eq!(broker.redeem(b, ticket, now), Err(Denial::UnknownTicket));
        let next = broker.register_resource(a, ResourceKind::ReadOnlyFile, Rights::READ).unwrap();
        assert_ne!(resource, next);
        let ticket = broker.issue(a, next, b, Rights::READ, now, ttl).unwrap();
        broker.revoke_peer(a);
        assert_eq!(broker.redeem(b, ticket, now), Err(Denial::UnknownTicket));
        assert_ne!(broker.register_peer().unwrap(), a);
    }

    #[test]
    fn rejects_incompatible_rights_and_unbounded_authority() {
        let mut broker = BrokerPolicy::default();
        let a = broker.register_peer().unwrap();
        let b = broker.register_peer().unwrap();
        assert_eq!(broker.register_resource(a, ResourceKind::ReadOnlySection, Rights::WRITE),
                   Err(Denial::InvalidRights));
        assert_eq!(broker.register_resource(a, ResourceKind::PipeReadEnd, Rights::WRITE),
                   Err(Denial::InvalidRights));
        let resource = broker.register_resource(a, ResourceKind::PipeWriteEnd, Rights::WRITE).unwrap();
        let now = Instant::now();
        assert_eq!(broker.issue(a, resource, b, Rights::WRITE, now, Duration::ZERO),
                   Err(Denial::InvalidLifetime));
        assert_eq!(broker.issue(a, resource, b, Rights::WRITE, now, MAX_TTL + Duration::from_secs(1)),
                   Err(Denial::InvalidLifetime));
        for _ in 0..MAX_TICKETS {
            broker.issue(a, resource, b, Rights::WRITE, now, MAX_TTL).unwrap();
        }
        assert_eq!(broker.issue(a, resource, b, Rights::WRITE, now, MAX_TTL), Err(Denial::Capacity));
        broker.revoke_peer(b);
        assert_eq!(broker.issue(a, resource, b, Rights::WRITE, now, MAX_TTL), Err(Denial::UnknownPeer));
    }
}
