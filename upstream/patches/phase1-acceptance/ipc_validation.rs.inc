// SPDX-License-Identifier: MPL-2.0
#![cfg(windows)]
use ipc_channel::ipc::{self, IpcOneShotServer, IpcSender, IpcSharedMemory};
use std::fs::OpenOptions;
use std::io::Write;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::null;
use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
use windows_sys::Win32::System::Memory::{CreateFileMappingW, PAGE_READWRITE};
use windows_sys::Win32::System::Threading::{CreateEventW, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

fn receive_raw<T>(data: &[u8], attachments: &[u8]) -> bool
where T: serde_core::Serialize + for<'de> serde_core::Deserialize<'de>,
{
    let (server, token) = IpcOneShotServer::<T>::new().unwrap();
    let mut pipe = OpenOptions::new().read(true).write(true)
        .open(format!(r"\\.\pipe\rust-ipc-{token}")).unwrap();
    let mut frame = Vec::new();
    frame.extend((data.len() as u32).to_ne_bytes());
    frame.extend((attachments.len() as u32).to_ne_bytes());
    frame.extend(data);
    frame.extend(attachments);
    pipe.write_all(&frame).unwrap();
    // Keep the client open while the server verifies its kernel PID.
    server.accept_from_pid(std::process::id()).is_err()
}

fn oob(channels: Vec<isize>, sections: Vec<(isize,u64)>, big: Option<(isize,u64)>) -> Vec<u8> {
    postcard::to_stdvec(&(std::process::id(), channels, sections, big)).unwrap()
}

#[test]
fn malformed_metadata_and_attachment_index_are_errors() {
    assert!(receive_raw::<u32>(&[0], &[0xff]));
    assert!(receive_raw::<IpcSender<u32>>(&[0], &[]));
}

#[test]
fn rejects_pseudohandle_event_and_process_as_channels() {
    let event = unsafe { CreateEventW(null(), 0, 0, null()) };
    assert!(!event.is_null());
    let event = unsafe { OwnedHandle::from_raw_handle(event) };
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, std::process::id()) };
    assert!(!process.is_null());
    let process = unsafe { OwnedHandle::from_raw_handle(process) };
    for raw in [-1isize, -2, event.as_raw_handle() as isize, process.as_raw_handle() as isize] {
        assert!(receive_raw::<IpcSender<u32>>(&[0], &oob(vec![raw], vec![], None)));
    }
    // A non-section object cannot be mapped as shared memory.
    assert!(receive_raw::<IpcSharedMemory>(&[0],
        &oob(vec![], vec![(event.as_raw_handle() as isize, 4096)], None)));
}

#[test]
fn rejects_out_of_bounds_section_and_fragment() {
    let mapping = unsafe { CreateFileMappingW(INVALID_HANDLE_VALUE, null(),
        PAGE_READWRITE, 0, 4096, null()) };
    assert!(!mapping.is_null());
    let mapping = unsafe { OwnedHandle::from_raw_handle(mapping) };
    assert!(receive_raw::<IpcSharedMemory>(&[0],
        &oob(vec![], vec![(mapping.as_raw_handle() as isize, 1024*1024)], None)));
    // Oversized fragmented data is rejected before reading its body.
    assert!(receive_raw::<Vec<u8>>(&[],
        &oob(vec![], vec![], Some((mapping.as_raw_handle() as isize, u32::MAX as u64)))));
    let (server, token) = IpcOneShotServer::<u32>::new().unwrap();
    let mut pipe = OpenOptions::new().read(true).write(true)
        .open(format!(r"\\.\pipe\rust-ipc-{token}")).unwrap();
    pipe.write_all(&u32::MAX.to_ne_bytes()).unwrap();
    pipe.write_all(&0u32.to_ne_bytes()).unwrap();
    assert!(server.accept_from_pid(std::process::id()).is_err());
}

#[test]
fn valid_channel_section_and_fragment_transfers() {
    let (tx, rx) = ipc::channel::<(IpcSender<u32>, IpcSharedMemory, Vec<u8>)>().unwrap();
    let (reply, result) = ipc::channel::<u32>().unwrap();
    let payload = vec![91u8; 128*1024];
    let expected = payload.clone();
    let reader = std::thread::spawn(move || {
        let (reply, memory, payload) = rx.recv().unwrap();
        assert_eq!(&*memory, b"URN shared memory");
        assert_eq!(payload, expected);
        reply.send(42).unwrap();
    });
    tx.send((reply, IpcSharedMemory::from_bytes(b"URN shared memory"), payload)).unwrap();
    assert_eq!(result.recv().unwrap(), 42);
    reader.join().unwrap();
}
