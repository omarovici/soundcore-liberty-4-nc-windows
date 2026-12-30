//! RFCOMM on macOS, through IOBluetooth.
//!
//! IOBluetooth belongs to the main thread: every call is made there and its callbacks arrive there.
//! Callers wait on their own thread, so `connect`, `send_raw` and `send_and_expect` must never be
//! called from the main thread. It would then be waiting for itself.

use crate::bluetooth::{is_update_service, BluetoothError, PairedDevice};
use crate::protocol::{self, InboundPacket, Model};
use dispatch2::{run_on_main, MainThreadBound};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol};
use objc2::{define_class, msg_send, AllocAnyThread, DefinedClass};
use objc2_foundation::{NSArray, NSString};
use objc2_io_bluetooth::{
    IOBluetoothDevice, IOBluetoothRFCOMMChannel, IOBluetoothSDPServiceRecord, IOBluetoothSDPUUID,
};
use std::cell::RefCell;
use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

const SERVICE_TIMEOUT: Duration = Duration::from_secs(8);
const OPEN_TIMEOUT: Duration = Duration::from_secs(8);
const IO_TIMEOUT: Duration = Duration::from_secs(3);

type IOReturn = i32;

enum Event {
    Opened(IOReturn),
    Data(Vec<u8>),
    Written(IOReturn),
    Closed,
}

struct Handler {
    events: Sender<Event>,
    closed: Arc<AtomicBool>,
    /// IOBluetooth reads these after the write call returns, so they stay here until it is done.
    writing: RefCell<VecDeque<Box<[u8]>>>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements and `ChannelDelegate` does not implement Drop.
    #[unsafe(super(NSObject))]
    #[ivars = Handler]
    struct ChannelDelegate;

    unsafe impl NSObjectProtocol for ChannelDelegate {}

    // Signatures follow IOBluetoothRFCOMMChannelDelegate.
    impl ChannelDelegate {
        #[unsafe(method(rfcommChannelOpenComplete:status:))]
        fn opened(&self, _channel: Option<&IOBluetoothRFCOMMChannel>, status: IOReturn) {
            let _ = self.ivars().events.send(Event::Opened(status));
        }

        #[unsafe(method(rfcommChannelData:data:length:))]
        fn data(&self, _channel: Option<&IOBluetoothRFCOMMChannel>, data: *mut c_void, length: usize) {
            if data.is_null() || length == 0 {
                return;
            }
            // SAFETY: IOBluetooth guarantees `length` readable bytes for the duration of the callback.
            let bytes = unsafe { std::slice::from_raw_parts(data.cast::<u8>(), length) };
            let _ = self.ivars().events.send(Event::Data(bytes.to_vec()));
        }

        #[unsafe(method(rfcommChannelWriteComplete:refcon:status:))]
        fn written(&self, _channel: Option<&IOBluetoothRFCOMMChannel>, _refcon: *mut c_void, status: IOReturn) {
            self.ivars().writing.borrow_mut().pop_front();
            let _ = self.ivars().events.send(Event::Written(status));
        }

        #[unsafe(method(rfcommChannelClosed:))]
        fn closed(&self, _channel: Option<&IOBluetoothRFCOMMChannel>) {
            self.ivars().closed.store(true, Ordering::Relaxed);
            let _ = self.ivars().events.send(Event::Closed);
        }
    }
);

struct Link {
    channel: Retained<IOBluetoothRFCOMMChannel>,
    delegate: Retained<ChannelDelegate>,
}

impl Drop for Link {
    fn drop(&mut self) {
        // SAFETY: runs on the main thread, because `Link` only exists inside `MainThreadBound`.
        unsafe {
            self.channel.setDelegate(None);
            self.channel.closeChannel();
        }
        // A write that never completed may still be read from. Leaking it is the safe choice.
        std::mem::forget(self.delegate.ivars().writing.take());
    }
}

pub struct RfcommConnection {
    link: MainThreadBound<Link>,
    events: Receiver<Event>,
    closed: Arc<AtomicBool>,
    pub model: Model,
    pub device_name: String,
    pub address: String,
}

fn failed(what: &str) -> BluetoothError {
    BluetoothError::ConnectFailed(what.to_string())
}

fn find_paired() -> Result<Vec<PairedDevice>, BluetoothError> {
    run_on_main(|_| {
        // SAFETY: main thread.
        let devices = unsafe { IOBluetoothDevice::pairedDevices() }
            .map(|list| list.to_vec())
            .unwrap_or_default();
        if devices.is_empty() {
            return Err(BluetoothError::NoAccess);
        }
        let supported = devices.into_iter().filter_map(|device| {
            let device = device.downcast::<IOBluetoothDevice>().ok()?;
            // SAFETY: main thread.
            let (name, address, connected) =
                unsafe { (device.nameOrAddress()?, device.addressString()?, device.isConnected()) };
            let name = name.to_string();
            Some(PairedDevice {
                model: Model::from_device_name(&name)?,
                name,
                address: address.to_string().replace('-', ":").to_uppercase(),
                connected,
            })
        });
        Ok(supported.collect())
    })
}

/// Call on the main thread only.
fn device_at(address: &str) -> Option<Retained<IOBluetoothDevice>> {
    let address = address.replace(':', "-").to_lowercase();
    unsafe { IOBluetoothDevice::deviceWithAddressString(Some(&NSString::from_str(&address))) }
}

/// macOS caches the services of a device. When ours is missing, ask the earbuds and wait for it.
fn find_channel_id(paired: &PairedDevice) -> Result<u8, BluetoothError> {
    let uuid = paired.model.rfcomm_uuid().to_be_bytes();
    let lookup = |ask_earbuds: bool| {
        run_on_main(|_| {
            let device = device_at(&paired.address)?;
            // SAFETY: main thread, and `uuid` holds the 16 bytes announced.
            unsafe {
                let uuid = IOBluetoothSDPUUID::uuidWithBytes_length(uuid.as_ptr().cast(), 16)?;
                let wanted = NSArray::from_slice(&[&uuid as &AnyObject]);
                let services = device.services().map(|list| list.to_vec()).unwrap_or_default();
                for service in services {
                    let Ok(record) = service.downcast::<IOBluetoothSDPServiceRecord>() else {
                        continue;
                    };
                    let name = record.getServiceName().map(|name| name.to_string());
                    let mut id = 0;
                    if record.hasServiceFromArray(Some(&wanted))
                        && !name.is_some_and(|name| is_update_service(name.as_bytes()))
                        && record.getRFCOMMChannelID(&mut id) == 0
                    {
                        return Some(id);
                    }
                }
                if ask_earbuds {
                    device.performSDPQuery(None);
                }
            }
            None
        })
    };

    if let Some(id) = lookup(true) {
        return Ok(id);
    }
    let deadline = Instant::now() + SERVICE_TIMEOUT;
    while Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(250));
        if let Some(id) = lookup(false) {
            return Ok(id);
        }
    }
    Err(BluetoothError::ServiceNotFound)
}

impl RfcommConnection {
    pub fn paired() -> Result<Vec<PairedDevice>, BluetoothError> {
        find_paired()
    }

    pub fn connect(paired: PairedDevice) -> Result<Self, BluetoothError> {
        let channel_id = find_channel_id(&paired)?;

        let (sender, events) = channel();
        let closed = Arc::new(AtomicBool::new(false));
        let link = run_on_main(|mtm| {
            let device = device_at(&paired.address).ok_or(BluetoothError::DeviceNotFound)?;
            let delegate = ChannelDelegate::alloc().set_ivars(Handler {
                events: sender,
                closed: closed.clone(),
                writing: RefCell::default(),
            });
            // SAFETY: NSObject's `init` has this signature.
            let delegate: Retained<ChannelDelegate> = unsafe { msg_send![super(delegate), init] };
            let mut channel = None;
            let target: &AnyObject = &delegate;
            // SAFETY: main thread. `Link` keeps the delegate alive and detaches it before it goes.
            let status = unsafe {
                device.openRFCOMMChannelAsync_withChannelID_delegate(
                    Some(&mut channel),
                    channel_id,
                    Some(target),
                )
            };
            match channel {
                Some(channel) if status == 0 => {
                    Ok(MainThreadBound::new(Link { channel, delegate }, mtm))
                }
                _ => Err(failed(&format!("macOS error 0x{status:08X}"))),
            }
        })?;

        let connection = Self {
            link,
            events,
            closed,
            model: paired.model,
            device_name: paired.name,
            address: paired.address,
        };
        // The channel only accepts data after this callback, even if it says it is open before.
        match connection.events.recv_timeout(OPEN_TIMEOUT) {
            Ok(Event::Opened(0)) => Ok(connection),
            Ok(Event::Opened(status)) => Err(failed(&format!("macOS error 0x{status:08X}"))),
            Ok(_) => Err(failed("the earbuds closed the connection")),
            Err(_) => Err(failed(
                "no answer. Close the soundcore app on your phone if it is open, then try again",
            )),
        }
    }

    pub fn is_connected(&self) -> bool {
        !self.closed.load(Ordering::Relaxed)
    }

    pub fn send_raw(&self, data: &[u8]) -> Result<(), BluetoothError> {
        self.write(data, &mut Vec::new())
    }

    /// `received` collects what the earbuds send while the write is on its way.
    fn write(&self, data: &[u8], received: &mut Vec<u8>) -> Result<(), BluetoothError> {
        let writes = self.link.get_on_main(|link| {
            // SAFETY: main thread.
            let mtu = match usize::from(unsafe { link.channel.getMTU() }) {
                0 => data.len().max(1),
                mtu => mtu,
            };
            let mut started = 0;
            for part in data.chunks(mtu) {
                let mut part: Box<[u8]> = part.into();
                let (pointer, length) = (part.as_mut_ptr(), part.len() as u16);
                let queue = &link.delegate.ivars().writing;
                // The bytes stay where they are when the box moves into the queue.
                queue.borrow_mut().push_back(part);
                // SAFETY: main thread, `length` is within the MTU, and the queue owns the bytes
                // until the completion callback.
                let status = unsafe {
                    link.channel
                        .writeAsync_length_refcon(pointer.cast(), length, std::ptr::null_mut())
                };
                if status != 0 {
                    queue.borrow_mut().pop_back();
                    return Err(BluetoothError::IoError(format!("macOS error 0x{status:08X}")));
                }
                started += 1;
            }
            Ok(started)
        })?;

        let deadline = Instant::now() + IO_TIMEOUT;
        let mut done = 0;
        while done < writes {
            match self.next_event(deadline)? {
                Event::Written(0) => done += 1,
                Event::Written(status) => {
                    return Err(BluetoothError::IoError(format!("macOS error 0x{status:08X}")))
                }
                Event::Data(bytes) => received.extend_from_slice(&bytes),
                _ => {}
            }
        }
        Ok(())
    }

    fn next_event(&self, deadline: Instant) -> Result<Event, BluetoothError> {
        let left = deadline.saturating_duration_since(Instant::now());
        match self.events.recv_timeout(left) {
            Ok(Event::Closed) => Err(BluetoothError::IoError("connection closed by earbuds".into())),
            Ok(event) => Ok(event),
            Err(_) => Err(BluetoothError::IoError("timed out waiting for the earbuds".into())),
        }
    }

    pub fn send_and_expect(
        &self,
        packet: &[u8],
        expected_cmd: [u8; 2],
    ) -> Result<InboundPacket, BluetoothError> {
        // Answers to earlier settings are still waiting here. They are of no use now.
        while let Ok(event) = self.events.try_recv() {
            if matches!(event, Event::Closed) {
                return Err(BluetoothError::IoError("connection closed by earbuds".into()));
            }
        }
        let mut received = Vec::with_capacity(256);
        self.write(packet, &mut received)?;
        let deadline = Instant::now() + IO_TIMEOUT;
        loop {
            while let Some(reply) = protocol::take_packet(&mut received) {
                if reply.command == expected_cmd {
                    return Ok(reply);
                }
            }
            if let Event::Data(bytes) = self.next_event(deadline)? {
                received.extend_from_slice(&bytes);
            }
        }
    }
}
