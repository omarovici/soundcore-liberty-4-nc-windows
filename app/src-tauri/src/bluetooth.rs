use crate::protocol::{
    self, EarbudState, Model, SoundModes, CMD_REQUEST_LDAC, CMD_REQUEST_STATE,
};
use crate::{a3028, d1202c};
use serde::Serialize;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum BluetoothError {
    #[error("no supported soundcore earbuds or headphones are paired with this computer")]
    DeviceNotFound,
    #[error("the earbuds did not offer their control service (make sure they are on, out of the case and connected)")]
    ServiceNotFound,
    #[error("no paired Bluetooth devices are visible to this app. Allow it under System Settings, Privacy & Security, Bluetooth, and pair your earbuds")]
    NoAccess,
    #[error("failed to connect to the earbuds: {0}")]
    ConnectFailed(String),
    #[error("RFCOMM I/O error: {0}")]
    IoError(String),
    #[error("not connected to earbuds")]
    NotConnected,
    #[error("the {0} does not have this setting")]
    Unsupported(&'static str),
    #[error("protocol error: {0}")]
    Protocol(#[from] protocol::ProtocolError),
}

/// A paired device that this app can control.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PairedDevice {
    /// Such as `AA:BB:CC:DD:EE:FF`.
    pub address: String,
    pub name: String,
    pub model: Model,
    pub connected: bool,
}

/// Connected devices come first, then the one that was used last.
pub(crate) fn choose(devices: Vec<PairedDevice>, last_used: &str) -> Option<PairedDevice> {
    devices
        .into_iter()
        .min_by_key(|d| (!d.connected, d.address != last_used))
}

#[cfg(windows)]
mod winrt_rfcomm {
    use super::*;
    use crate::protocol::InboundPacket;
    use std::mem::{size_of, zeroed};
    use windows::core::GUID;
    use windows::Devices::Bluetooth::Rfcomm::{RfcommDeviceService, RfcommServiceId};
    use windows::Devices::Bluetooth::{
        BluetoothCacheMode, BluetoothConnectionStatus, BluetoothDevice,
    };
    use windows::Networking::Sockets::{SocketProtectionLevel, StreamSocket};
    use windows::Storage::Streams::{DataReader, DataWriter, InputStreamOptions};
    use windows_sys::Win32::Devices::Bluetooth::{
        BluetoothFindDeviceClose, BluetoothFindFirstDevice, BluetoothFindNextDevice,
        BLUETOOTH_DEVICE_INFO, BLUETOOTH_DEVICE_SEARCH_PARAMS,
    };

    pub struct RfcommConnection {
        device: BluetoothDevice,
        socket: StreamSocket,
        reader: DataReader,
        writer: DataWriter,
        pub model: Model,
        pub device_name: String,
        pub address: String,
    }

    // StreamSocket/DataReader/DataWriter are agile WinRT objects safe to move across threads
    unsafe impl Send for RfcommConnection {}

    impl Drop for RfcommConnection {
        fn drop(&mut self) {
            let _ = self.socket.Close();
        }
    }

    fn format_bt_addr(addr: u64) -> String {
        format!(
            "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
            (addr >> 40) & 0xFF,
            (addr >> 32) & 0xFF,
            (addr >> 24) & 0xFF,
            (addr >> 16) & 0xFF,
            (addr >> 8) & 0xFF,
            addr & 0xFF
        )
    }

    fn find_paired() -> Result<Vec<PairedDevice>, BluetoothError> {
        unsafe {
            let mut search_params: BLUETOOTH_DEVICE_SEARCH_PARAMS = zeroed();
            search_params.dwSize = size_of::<BLUETOOTH_DEVICE_SEARCH_PARAMS>() as u32;
            search_params.fReturnAuthenticated = 1;
            search_params.fReturnRemembered = 1;
            search_params.fReturnConnected = 1;
            search_params.fReturnUnknown = 0;
            search_params.fIssueInquiry = 0;
            search_params.cTimeoutMultiplier = 1;

            let mut dev_info: BLUETOOTH_DEVICE_INFO = zeroed();
            dev_info.dwSize = size_of::<BLUETOOTH_DEVICE_INFO>() as u32;

            let handle = BluetoothFindFirstDevice(&search_params, &mut dev_info);
            if handle.is_null() {
                return Err(BluetoothError::DeviceNotFound);
            }

            let mut found = Vec::new();
            loop {
                let name_len = dev_info
                    .szName
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(dev_info.szName.len());
                let name = String::from_utf16_lossy(&dev_info.szName[..name_len]);
                if let Some(model) = Model::from_device_name(&name) {
                    found.push(PairedDevice {
                        address: format_bt_addr(dev_info.Address.Anonymous.ullLong),
                        name,
                        model,
                        connected: dev_info.fConnected != 0,
                    });
                }
                if BluetoothFindNextDevice(handle, &mut dev_info) == 0 {
                    break;
                }
            }
            BluetoothFindDeviceClose(handle);
            Ok(found)
        }
    }

    /// The name the device gives a service, still with the header of its SDP data element.
    fn service_name(service: &RfcommDeviceService) -> Option<Vec<u8>> {
        const SERVICE_NAME: u32 = 0x0100;
        let attributes = service.GetSdpRawAttributesAsync().ok()?.join().ok()?;
        let value = attributes.Lookup(SERVICE_NAME).ok()?;
        let mut name = vec![0; value.Length().ok()? as usize];
        DataReader::FromBuffer(&value).ok()?.ReadBytes(&mut name).ok()?;
        Some(name)
    }

    impl RfcommConnection {
        pub fn paired() -> Result<Vec<PairedDevice>, BluetoothError> {
            find_paired()
        }

        pub fn connect(target: PairedDevice) -> Result<Self, BluetoothError> {
            let bt_addr = u64::from_str_radix(&target.address.replace(':', ""), 16)
                .map_err(|_| BluetoothError::DeviceNotFound)?;
            let model = target.model;

            let device = BluetoothDevice::FromBluetoothAddressAsync(bt_addr)
                .map_err(|e| BluetoothError::ConnectFailed(e.to_string()))?
                .join()
                .map_err(|e| BluetoothError::ConnectFailed(e.to_string()))?;

            let service_id = RfcommServiceId::FromUuid(GUID::from_u128(model.rfcomm_uuid()))
                .map_err(|e| BluetoothError::ConnectFailed(e.to_string()))?;

            // Try Cached first (instant), fall back to Uncached if not found
            let mut services = device
                .GetRfcommServicesForIdWithCacheModeAsync(&service_id, BluetoothCacheMode::Cached)
                .map_err(|e| BluetoothError::ConnectFailed(e.to_string()))?
                .join()
                .map_err(|e| BluetoothError::ConnectFailed(e.to_string()))?
                .Services()
                .map_err(|e| BluetoothError::ConnectFailed(e.to_string()))?;

            if services.Size().unwrap_or(0) == 0 {
                services = device
                    .GetRfcommServicesForIdWithCacheModeAsync(
                        &service_id,
                        BluetoothCacheMode::Uncached,
                    )
                    .map_err(|e| BluetoothError::ConnectFailed(e.to_string()))?
                    .join()
                    .map_err(|e| BluetoothError::ConnectFailed(e.to_string()))?
                    .Services()
                    .map_err(|e| BluetoothError::ConnectFailed(e.to_string()))?;
            }

            if services.Size().unwrap_or(0) == 0 {
                return Err(BluetoothError::ServiceNotFound);
            }

            let service = services
                .into_iter()
                .find(|service| !service_name(service).is_some_and(|name| is_update_service(&name)))
                .ok_or(BluetoothError::ServiceNotFound)?;

            let host_name = service
                .ConnectionHostName()
                .map_err(|e| BluetoothError::ConnectFailed(e.to_string()))?;
            let service_name = service
                .ConnectionServiceName()
                .map_err(|e| BluetoothError::ConnectFailed(e.to_string()))?;

            let socket = StreamSocket::new()
                .map_err(|e| BluetoothError::ConnectFailed(e.to_string()))?;

            socket
                .ConnectWithProtectionLevelAsync(
                    &host_name,
                    &service_name,
                    SocketProtectionLevel::BluetoothEncryptionAllowNullAuthentication,
                )
                .map_err(|e| BluetoothError::ConnectFailed(e.to_string()))?
                .join()
                .map_err(|e| BluetoothError::ConnectFailed(e.to_string()))?;

            let input = socket
                .InputStream()
                .map_err(|e| BluetoothError::ConnectFailed(e.to_string()))?;
            let output = socket
                .OutputStream()
                .map_err(|e| BluetoothError::ConnectFailed(e.to_string()))?;

            let reader = DataReader::CreateDataReader(&input)
                .map_err(|e| BluetoothError::ConnectFailed(e.to_string()))?;
            reader
                .SetInputStreamOptions(InputStreamOptions::Partial)
                .map_err(|e| BluetoothError::ConnectFailed(e.to_string()))?;

            let writer = DataWriter::CreateDataWriter(&output)
                .map_err(|e| BluetoothError::ConnectFailed(e.to_string()))?;

            Ok(Self {
                device,
                socket,
                reader,
                writer,
                model,
                device_name: target.name,
                address: target.address,
            })
        }

        pub fn is_connected(&self) -> bool {
            self.device
                .ConnectionStatus()
                .map(|s| s == BluetoothConnectionStatus::Connected)
                .unwrap_or(false)
        }

        pub fn send_raw(&self, data: &[u8]) -> Result<(), BluetoothError> {
            self.writer
                .WriteBytes(data)
                .map_err(|e| BluetoothError::IoError(e.to_string()))?;
            self.writer
                .StoreAsync()
                .map_err(|e| BluetoothError::IoError(e.to_string()))?
                .join()
                .map_err(|e| BluetoothError::IoError(e.to_string()))?;
            Ok(())
        }

        pub fn recv_packet(&self) -> Result<InboundPacket, BluetoothError> {
            use std::sync::{
                atomic::{AtomicBool, Ordering},
                Arc,
            };
            use std::time::Duration;

            let mut acc: Vec<u8> = Vec::with_capacity(256);

            // Accumulate RFCOMM chunks with a 3-second timeout per read
            for _ in 0..8 {
                let op = self
                    .reader
                    .LoadAsync(512)
                    .map_err(|e| BluetoothError::IoError(e.to_string()))?;

                let done = Arc::new(AtomicBool::new(false));
                let done_clone = done.clone();
                let op_cancel = op.clone();
                std::thread::spawn(move || {
                    for _ in 0..30 {
                        if done_clone.load(Ordering::Relaxed) {
                            return;
                        }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                    if !done_clone.load(Ordering::Relaxed) {
                        let _ = op_cancel.Cancel();
                    }
                });

                let res = op.join();
                done.store(true, Ordering::Relaxed);

                let loaded = res.map_err(|e| {
                    BluetoothError::IoError(format!("read timed out or aborted: {e}"))
                })?;

                if loaded == 0 {
                    return Err(BluetoothError::IoError(
                        "connection closed by earbuds".to_string(),
                    ));
                }

                let mut chunk = vec![0u8; loaded as usize];
                self.reader
                    .ReadBytes(&mut chunk)
                    .map_err(|e| BluetoothError::IoError(e.to_string()))?;
                eprintln!("[L4NC RFCOMM RX] {} bytes: {:02X?}", chunk.len(), &chunk[..chunk.len().min(32)]);
                acc.extend_from_slice(&chunk);

                // Sync to 09 FF 00 00 00 inbound header if there's leading noise
                if let Some(pos) = acc
                    .windows(5)
                    .position(|w| w == protocol::HEADER_INBOUND)
                {
                    if pos > 0 {
                        acc.drain(..pos);
                    }
                    if acc.len() >= 9 {
                        let total_len = u16::from_le_bytes([acc[7], acc[8]]) as usize;
                        if total_len >= 10 && acc.len() >= total_len {
                            return Ok(protocol::parse_inbound_packet(&acc[..total_len])?);
                        }
                    }
                }
            }

            Err(BluetoothError::IoError(format!(
                "incomplete RFCOMM packet ({} bytes received)",
                acc.len()
            )))
        }

        pub fn send_and_expect(
            &self,
            packet: &[u8],
            expected_cmd: [u8; 2],
        ) -> Result<InboundPacket, BluetoothError> {
            self.send_raw(packet)?;
            for _ in 0..5 {
                let resp = self.recv_packet()?;
                if resp.command == expected_cmd {
                    return Ok(resp);
                }
            }
            Err(BluetoothError::IoError(format!(
                "timed out waiting for response [{:02X}, {:02X}]",
                expected_cmd[0], expected_cmd[1]
            )))
        }
    }
}

/// Other systems build and run, but find no earbuds.
#[cfg(not(any(windows, target_os = "macos")))]
mod no_rfcomm {
    use super::*;
    use crate::protocol::InboundPacket;

    pub struct RfcommConnection {
        pub model: Model,
        pub device_name: String,
        pub address: String,
    }

    impl RfcommConnection {
        pub fn paired() -> Result<Vec<PairedDevice>, BluetoothError> {
            Ok(Vec::new())
        }

        pub fn connect(_target: PairedDevice) -> Result<Self, BluetoothError> {
            Err(BluetoothError::DeviceNotFound)
        }

        pub fn is_connected(&self) -> bool {
            false
        }

        pub fn send_raw(&self, _data: &[u8]) -> Result<(), BluetoothError> {
            Err(BluetoothError::NotConnected)
        }

        pub fn send_and_expect(
            &self,
            _packet: &[u8],
            _expected_cmd: [u8; 2],
        ) -> Result<InboundPacket, BluetoothError> {
            Err(BluetoothError::NotConnected)
        }
    }
}

#[cfg(target_os = "macos")]
pub use crate::macos_rfcomm::RfcommConnection;
#[cfg(not(any(windows, target_os = "macos")))]
pub use no_rfcomm::RfcommConnection;
#[cfg(windows)]
pub use winrt_rfcomm::RfcommConnection;

/// Models whose settings are written as changes to the last state they reported.
enum Snapshot {
    R60iNc(d1202c::Snapshot),
    LifeQ30(a3028::Snapshot),
}

/// The Life Q30 has two serial port services: "Spp1" for settings and "OTA1" for firmware updates.
/// The second accepts a connection but never answers.
pub(crate) fn is_update_service(name: &[u8]) -> bool {
    name.windows(3).any(|part| part == b"OTA")
}

/// The state a change leads to, and the packet that makes it. `None`: the model cannot do this.
type Change = Option<(Snapshot, Vec<u8>)>;

impl Snapshot {
    fn write_to(&self, state: &mut EarbudState) {
        match self {
            Self::R60iNc(now) => now.write_to(state),
            Self::LifeQ30(now) => now.write_to(state),
        }
    }

    fn set_sound_modes(&self, modes: &SoundModes) -> Change {
        Some(match self {
            Self::R60iNc(now) => r60i(now.set_sound_modes(modes)),
            Self::LifeQ30(now) => q30(now.set_sound_modes(modes)),
        })
    }

    fn set_equalizer(&self, preset_id: u16, bands: &[i16; 8]) -> Change {
        Some(match self {
            Self::R60iNc(now) => r60i(now.set_equalizer(preset_id, bands)),
            Self::LifeQ30(now) => q30(now.set_equalizer(preset_id, bands)),
        })
    }

    fn set_surround(&self, enabled: bool) -> Change {
        match self {
            Self::R60iNc(now) => Some(r60i(now.set_surround(enabled))),
            Self::LifeQ30(_) => None,
        }
    }

    fn set_button(&self, side: u8, button_id: u8, action_id: u8) -> Change {
        match self {
            Self::R60iNc(now) => now.set_button(side, button_id, action_id).map(r60i),
            Self::LifeQ30(_) => None,
        }
    }
}

fn r60i((next, packet): (d1202c::Snapshot, Vec<u8>)) -> (Snapshot, Vec<u8>) {
    (Snapshot::R60iNc(next), packet)
}

fn q30((next, packet): (a3028::Snapshot, Vec<u8>)) -> (Snapshot, Vec<u8>) {
    (Snapshot::LifeQ30(next), packet)
}

#[derive(Default)]
pub struct EarbudClient {
    conn: Option<RfcommConnection>,
    snapshot: Option<Snapshot>,
    pub state: EarbudState,
}

impl EarbudClient {
    /// Connects to the device at `address`, or without one to the best match (see `choose`).
    pub fn connect(
        &mut self,
        address: Option<&str>,
        last_used: &str,
    ) -> Result<EarbudState, BluetoothError> {
        if address.is_none() && self.check_connection().connected {
            return Ok(self.state.clone());
        }
        let mut devices = RfcommConnection::paired()?;
        if let Some(address) = address {
            devices.retain(|d| d.address == address);
        }
        let target = choose(devices, last_used).ok_or(BluetoothError::DeviceNotFound)?;
        // Close an existing connection first: the earbuds accept one at a time.
        self.disconnect();
        // Before connecting, so a failed attempt does not leave the options of another model.
        self.state = EarbudState {
            model: target.model,
            battery_steps: target.model.battery_steps(),
            device_name: target.name.clone(),
            bt_address: target.address.clone(),
            ..EarbudState::default()
        };
        self.conn = Some(RfcommConnection::connect(target)?);
        self.state.connected = true;
        self.refresh_state()
    }

    /// Also used when a connection turns out to be dead, so the app never keeps a broken socket.
    pub fn disconnect(&mut self) {
        self.conn = None;
        self.snapshot = None;
        self.state.connected = false;
    }

    pub fn check_connection(&mut self) -> EarbudState {
        if self.conn.as_ref().is_some_and(|conn| !conn.is_connected()) {
            self.disconnect();
        }
        self.state.clone()
    }

    fn send_checked(&mut self, packet: &[u8]) -> Result<(), BluetoothError> {
        let conn = self.conn.as_ref().ok_or(BluetoothError::NotConnected)?;
        let res = conn.send_raw(packet);
        if res.is_err() {
            self.disconnect();
        }
        res
    }

    /// Sends a change and keeps the state it leads to.
    fn apply(&mut self, change: Change) -> Result<EarbudState, BluetoothError> {
        let (next, packet) = change.ok_or(self.unsupported())?;
        self.send_checked(&packet)?;
        next.write_to(&mut self.state);
        self.snapshot = Some(next);
        Ok(self.state.clone())
    }

    fn unsupported(&self) -> BluetoothError {
        BluetoothError::Unsupported(self.state.model.label())
    }

    fn read_state(&mut self) -> Result<(), BluetoothError> {
        let conn = self.conn.as_ref().ok_or(BluetoothError::NotConnected)?;
        let reply = conn.send_and_expect(&protocol::cmd_request_state(), CMD_REQUEST_STATE)?;
        match conn.model {
            Model::Liberty4Nc => {
                protocol::parse_a3947_state_body(&reply.body, &mut self.state)?;
                if let Ok(ldac_pkt) =
                    conn.send_and_expect(&protocol::cmd_request_ldac_state(), CMD_REQUEST_LDAC)
                {
                    if let Some(&b) = ldac_pkt.body.first() {
                        self.state.ldac_enabled = b != 0;
                    }
                }
            }
            Model::R60iNc => self.keep(Snapshot::R60iNc(d1202c::Snapshot::parse(&reply.body)?)),
            Model::LifeQ30 => self.keep(Snapshot::LifeQ30(a3028::Snapshot::parse(&reply.body)?)),
        }
        Ok(())
    }

    fn keep(&mut self, snapshot: Snapshot) {
        snapshot.write_to(&mut self.state);
        self.snapshot = Some(snapshot);
    }

    pub fn refresh_state(&mut self) -> Result<EarbudState, BluetoothError> {
        if let Err(e) = self.read_state() {
            self.disconnect();
            return Err(e);
        }
        Ok(self.state.clone())
    }

    pub fn set_sound_modes(&mut self, modes: SoundModes) -> Result<EarbudState, BluetoothError> {
        if let Some(now) = &self.snapshot {
            return self.apply(now.set_sound_modes(&modes));
        }
        self.send_checked(&protocol::cmd_set_sound_modes(&modes))?;
        self.state.sound_modes = modes;
        Ok(self.state.clone())
    }

    pub fn set_gaming_mode(&mut self, enabled: bool) -> Result<EarbudState, BluetoothError> {
        if !self.state.model.has_game_mode() {
            return Err(self.unsupported());
        }
        self.send_checked(&protocol::cmd_set_gaming_mode(enabled))?;
        self.state.gaming_mode = enabled;
        Ok(self.state.clone())
    }

    pub fn set_ldac_firmware(&mut self, enabled: bool) -> Result<EarbudState, BluetoothError> {
        if !self.state.model.has_ldac() {
            return Err(self.unsupported());
        }
        self.send_checked(&protocol::cmd_set_ldac(enabled))?;
        self.state.ldac_enabled = enabled;
        if enabled {
            self.state.dual_connections = false;
        }
        // Earbuds reboot Bluetooth briefly when toggling LDAC
        self.disconnect();
        Ok(self.state.clone())
    }

    pub fn set_surround_sound(&mut self, enabled: bool) -> Result<EarbudState, BluetoothError> {
        if let Some(now) = &self.snapshot {
            return self.apply(now.set_surround(enabled));
        }
        self.send_checked(&protocol::cmd_set_surround_sound(enabled))?;
        self.state.surround_sound = enabled;
        Ok(self.state.clone())
    }

    pub fn set_touch_lock(&mut self, enabled: bool) -> Result<EarbudState, BluetoothError> {
        if !self.state.model.has_touch_lock() {
            return Err(self.unsupported());
        }
        self.send_checked(&protocol::cmd_set_touch_lock(enabled))?;
        self.state.touch_lock = enabled;
        Ok(self.state.clone())
    }

    pub fn set_equalizer(
        &mut self,
        preset_id: u16,
        bands: [i16; 8],
    ) -> Result<EarbudState, BluetoothError> {
        if let Some(now) = &self.snapshot {
            return self.apply(now.set_equalizer(preset_id, &bands));
        }
        self.send_checked(&protocol::cmd_set_equalizer(preset_id, &bands))?;
        self.state.eq_preset_id = preset_id;
        self.state.eq_bands = bands;
        Ok(self.state.clone())
    }

    pub fn set_button_action(
        &mut self,
        side: u8,
        button_id: u8,
        action_id: u8,
    ) -> Result<EarbudState, BluetoothError> {
        if let Some(now) = &self.snapshot {
            return self.apply(now.set_button(side, button_id, action_id));
        }
        if action_id == 0xFF {
            self.send_checked(&protocol::cmd_set_button_enabled(side, button_id, false))?;
        } else {
            self.send_checked(&protocol::cmd_set_button_enabled(side, button_id, true))?;
            self.send_checked(&protocol::cmd_set_button_action(side, button_id, action_id))?;
        }
        match (side, button_id) {
            (0, 2) => self.state.buttons.left_single = action_id,
            (1, 2) => self.state.buttons.right_single = action_id,
            (0, 0) => self.state.buttons.left_double = action_id,
            (1, 0) => self.state.buttons.right_double = action_id,
            (0, 5) => self.state.buttons.left_triple = action_id,
            (1, 5) => self.state.buttons.right_triple = action_id,
            (0, 1) => self.state.buttons.left_long = action_id,
            (1, 1) => self.state.buttons.right_long = action_id,
            _ => {}
        }
        Ok(self.state.clone())
    }

    pub fn reset_buttons(&mut self) -> Result<EarbudState, BluetoothError> {
        if self.state.model.is_headphones() {
            return Err(self.unsupported());
        }
        self.send_checked(&protocol::cmd_reset_buttons())?;
        let _ = self.refresh_state();
        Ok(self.state.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_uses_the_firmware_update_service() {
        assert!(is_update_service(b"OTA1"));
        assert!(is_update_service(b"\x25\x04OTA1"));
        assert!(!is_update_service(b"Spp1"));
        assert!(!is_update_service(b""));
    }

    fn device(address: &str, connected: bool) -> PairedDevice {
        PairedDevice {
            address: address.into(),
            name: String::new(),
            model: Model::LifeQ30,
            connected,
        }
    }

    #[test]
    fn chooses_connected_devices_first_then_the_last_used() {
        let pick = |devices: &[PairedDevice], last: &str| {
            choose(devices.to_vec(), last).map(|d| d.address)
        };
        let (a, b) = (device("A", true), device("B", true));
        assert_eq!(pick(&[a.clone(), b.clone()], "").as_deref(), Some("A"));
        assert_eq!(pick(&[a.clone(), b], "B").as_deref(), Some("B"));
        assert_eq!(pick(&[device("B", false), a], "B").as_deref(), Some("A"));
        assert_eq!(pick(&[device("A", false), device("B", false)], "B").as_deref(), Some("B"));
        assert_eq!(pick(&[], "B"), None);
    }

    #[test]
    fn life_q30_refuses_settings_it_does_not_have() {
        let mut body = [0; 60];
        body[39..].fill(b'0');
        let now = Snapshot::LifeQ30(a3028::Snapshot::parse(&body).unwrap());
        assert!(now.set_surround(true).is_none());
        assert!(now.set_button(0, 0, 0).is_none());
        assert!(now.set_equalizer(0, &[0; 8]).is_some());
    }
}
