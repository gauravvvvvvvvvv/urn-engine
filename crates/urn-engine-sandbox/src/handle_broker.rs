// SPDX-License-Identifier: MPL-2.0
//! Narrow OS-backed broker experiment: host-opened regular read-only files.
//! No renderer transport is connected. All public methods must be invoked
//! by trusted host code on a single serialized broker thread.
use crate::broker_policy::{Denial, Dispatch, DispatchError, PeerId, ResourceId, ResourceKind, Rights, RouteId, RoutedBroker, TicketId};
use crate::process::ContentProcess;
use std::collections::BTreeMap;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::io::{AsRawHandle, OwnedHandle};
use std::path::Path;
use std::time::Instant;
use windows_sys::Win32::Foundation::{DuplicateHandle, WAIT_TIMEOUT};
use windows_sys::Win32::Storage::FileSystem::FILE_GENERIC_READ;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, WaitForSingleObject};
use windows_sys::Win32::System::Pipes::GetNamedPipeClientProcessId;

#[derive(Debug)]
pub enum BrokerError {
    Policy(Denial),
    Dispatch(DispatchError),
    Os(io::Error),
    DeadPeer,
    Unsupported,
    WrongPipePeer,
}

impl From<Denial> for BrokerError {
    fn from(value: Denial) -> Self { Self::Policy(value) }
}
impl From<DispatchError> for BrokerError {
    fn from(value: DispatchError) -> Self { Self::Dispatch(value) }
}
impl From<io::Error> for BrokerError {
    fn from(value: io::Error) -> Self { Self::Os(value) }
}

struct ProcessLease {
    process: OwnedHandle,
    pid: u32,
}

/// Owns the server end of a connected host-created pipe; identity is
/// assigned by the host and cannot be supplied in the frame.
pub struct AuthenticatedPipe {
    handle: OwnedHandle,
    peer: PeerId,
    route: RouteId,
}

struct FileLease {
    owner: PeerId,
    file: File,
}

/// This value is meaningful ONLY in the authenticated recipient's handle
/// table. It is not an owned handle in the broker's own process.
pub struct RemoteReadHandle(usize);
impl RemoteReadHandle {
    /// Use only in the reply on the already authenticated endpoint. If
    /// delivery fails, the launcher must terminate the recipient job rather
    /// than try closing a possibly reused remote numeric handle.
    pub fn into_wire_value(self) -> u64 { self.0 as u64 }
}

pub enum Reply {
    Ticket(TicketId),
    ReadHandle(RemoteReadHandle),
}

#[derive(Default)]
pub struct HandleBroker {
    policy: RoutedBroker,
    peers: BTreeMap<PeerId, ProcessLease>,
    files: BTreeMap<ResourceId, FileLease>,
}

impl HandleBroker {
    pub fn register_launched_peer(&mut self, child: &ContentProcess) -> Result<PeerId, BrokerError> {
        self.register_process(child.broker_process_handle()?, child.id())
    }

    fn register_process(&mut self, process: OwnedHandle, pid: u32) -> Result<PeerId, BrokerError> {
        if pid == 0 { return Err(BrokerError::DeadPeer); }
        if unsafe { WaitForSingleObject(process.as_raw_handle(), 0) } != WAIT_TIMEOUT {
            return Err(BrokerError::DeadPeer);
        }
        let peer = self.policy.register_peer()?;
        self.peers.insert(peer, ProcessLease { process, pid });
        Ok(peer)
    }

    /// Only the trusted host selects the path. No renderer path, write handle,
    /// process handle, pipe, device or section may be registered here.
    pub fn register_read_file(&mut self, owner: PeerId, path: &Path) -> Result<ResourceId, BrokerError> {
        self.live(owner)?;
        let metadata = std::fs::symlink_metadata(path)?;
        if !metadata.is_file() || metadata.file_type().is_symlink() {
            return Err(BrokerError::Unsupported);
        }
        let file = OpenOptions::new().read(true).open(path)?;
        if !file.metadata()?.is_file() { return Err(BrokerError::Unsupported); }
        let id = self.policy.register_resource(owner, ResourceKind::ReadOnlyFile, Rights::READ)?;
        self.files.insert(id, FileLease { owner, file });
        Ok(id)
    }

    pub fn register_route(&mut self, sender: PeerId, receiver: PeerId) -> Result<RouteId, BrokerError> {
        self.live(sender)?;
        self.live(receiver)?;
        Ok(self.policy.register_route(sender, receiver)?)
    }

    fn live(&self, peer: PeerId) -> Result<&ProcessLease, BrokerError> {
        let process = self.peers.get(&peer).ok_or(BrokerError::DeadPeer)?;
        if unsafe { WaitForSingleObject(process.process.as_raw_handle(), 0) } != WAIT_TIMEOUT {
            return Err(BrokerError::DeadPeer);
        }
        Ok(process)
    }

    fn verify_pipe(&self, pipe: &OwnedHandle, peer: PeerId) -> Result<(), BrokerError> {
        let lease = self.live(peer)?;
        let mut actual = 0;
        if unsafe { GetNamedPipeClientProcessId(pipe.as_raw_handle(), &mut actual) } == 0 {
            return Err(io::Error::last_os_error().into());
        }
        // Recheck the retained exact process after the kernel query. PID
        // reuse cannot identify a different process while this one is alive.
        self.live(peer)?;
        if actual != lease.pid { return Err(BrokerError::WrongPipePeer); }
        Ok(())
    }

    /// Server must have been created by the trusted host with a restrictive
    /// DACL and PIPE_REJECT_REMOTE_CLIENTS. Call only after connection.
    /// Never accept a pipe handle or route identifier from renderer data.
    pub fn bind_connected_pipe(&self, handle: OwnedHandle, peer: PeerId, route: RouteId)
        -> Result<AuthenticatedPipe, BrokerError>
    {
        self.verify_pipe(&handle, peer)?;
        Ok(AuthenticatedPipe { handle, peer, route })
    }

    /// Called by a bounded transport worker after reading one complete frame
    /// from this same connected pipe. This does not itself do blocking I/O.
    pub fn dispatch_from_pipe(&mut self, endpoint: &AuthenticatedPipe, frame: &[u8], now: Instant)
        -> Result<Reply, BrokerError>
    {
        self.verify_pipe(&endpoint.handle, endpoint.peer)?;
        self.dispatch(endpoint.peer, endpoint.route, frame, now)
    }

    /// The authenticated transport must supply both peer and route. The
    /// frame cannot contain a source HANDLE, a PID or a target HANDLE.
    fn dispatch(&mut self, peer: PeerId, route: RouteId, frame: &[u8], now: Instant) -> Result<Reply, BrokerError> {
        self.live(peer)?;
        match self.policy.dispatch(peer, route, frame, now)? {
            Dispatch::Ticket(ticket) => Ok(Reply::Ticket(ticket)),
            Dispatch::Transfer(transfer) => {
                if transfer.kind != ResourceKind::ReadOnlyFile || transfer.rights != Rights::READ {
                    return Err(BrokerError::Unsupported);
                }
                self.live(transfer.sender)?;
                let destination = self.live(transfer.receiver)?;
                let lease = self.files.get(&transfer.resource).ok_or(BrokerError::Unsupported)?;
                if lease.owner != transfer.sender { return Err(BrokerError::Unsupported); }
                // Exact destination process object retained through the call.
                // Explicit read rights; no DUPLICATE_SAME_ACCESS and no
                // inheritance. Broker-owned source was opened read-only.
                let mut remote = std::ptr::null_mut();
                let result = unsafe {
                    DuplicateHandle(GetCurrentProcess(), lease.file.as_raw_handle(),
                        destination.process.as_raw_handle(), &mut remote, FILE_GENERIC_READ, 0, 0)
                };
                if result == 0 { return Err(io::Error::last_os_error().into()); }
                Ok(Reply::ReadHandle(RemoteReadHandle(remote as usize)))
            }
        }
    }

    pub fn revoke_resource(&mut self, resource: ResourceId) {
        self.policy.revoke_resource(resource);
        self.files.remove(&resource);
    }
    pub fn revoke_peer(&mut self, peer: PeerId) {
        self.policy.revoke_peer(peer);
        self.files.retain(|_, lease| lease.owner != peer);
        self.peers.remove(&peer);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::os::windows::io::FromRawHandle;
    use windows_sys::Win32::System::Threading::PROCESS_DUP_HANDLE;

    fn self_process() -> OwnedHandle {
        let current = unsafe { GetCurrentProcess() };
        let mut owned = std::ptr::null_mut();
        assert_ne!(unsafe { DuplicateHandle(current, current, current, &mut owned,
            PROCESS_DUP_HANDLE | 0x0010_0000, 0, 0) }, 0);
        unsafe { OwnedHandle::from_raw_handle(owned) }
    }

    fn frame(op: u8, rights: u8, id: u64) -> [u8;16] {
        let mut f=[0;16];f[..4].copy_from_slice(b"URNB");f[4]=1;f[5]=op;f[6]=rights;
        f[8..].copy_from_slice(&id.to_le_bytes());f
    }

    #[test]
    fn non_pipe_handles_cannot_authenticate() {
        let mut broker = HandleBroker::default();
        let a = broker.register_process(self_process(), std::process::id()).unwrap();
        let b = broker.register_process(self_process(), std::process::id()).unwrap();
        let route = broker.register_route(a,b).unwrap();
        assert!(broker.bind_connected_pipe(self_process(), a, route).is_err());
    }

    #[test]
    fn actual_readonly_handle_and_one_use_ticket() {
        let root=tempfile::tempdir().unwrap();
        let path=root.path().join("synthetic");
        std::fs::write(&path,b"read-only").unwrap();
        let mut broker=HandleBroker::default();
        // Synthetic self-process test: two logical peers, no OS isolation claim.
        let a=broker.register_process(self_process(), std::process::id()).unwrap();
        let b=broker.register_process(self_process(), std::process::id()).unwrap();
        let route=broker.register_route(a,b).unwrap();
        let resource=broker.register_read_file(a,&path).unwrap();
        let now=Instant::now();
        assert!(broker.dispatch(a,route,&frame(1,2,resource.wire_id()),now).is_err());
        let Reply::Ticket(ticket)=broker.dispatch(a,route,&frame(1,1,resource.wire_id()),now).unwrap() else { panic!() };
        let redeem=frame(2,0,ticket.wire_id());
        assert!(broker.dispatch(a,route,&redeem,now).is_err());
        let Reply::ReadHandle(remote)=broker.dispatch(b,route,&redeem,now).unwrap() else { panic!() };
        let mut file=unsafe { File::from_raw_handle(remote.into_wire_value() as usize as _) };
        let mut text=String::new(); file.read_to_string(&mut text).unwrap();
        assert_eq!(text,"read-only");
        assert!(file.write_all(b"forbidden").is_err());
        assert!(broker.dispatch(b,route,&redeem,now).is_err());
        broker.revoke_peer(a);
        assert!(broker.dispatch(a,route,&frame(1,1,resource.wire_id()),now).is_err());
    }
}
