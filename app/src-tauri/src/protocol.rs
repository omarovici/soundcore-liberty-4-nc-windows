use serde::{Deserialize, Serialize};
use thiserror::Error;

/// The earbuds this app can control. To add one, start here and follow CONTRIBUTING.md.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Model {
    /// A3947
    #[default]
    Liberty4Nc,
    /// D1202C
    R60iNc,
    /// A3028
    LifeQ30,
}

impl Model {
    pub fn from_device_name(name: &str) -> Option<Self> {
        let name = name.to_lowercase();
        let has = |part: &str| name.contains(part);
        if has("liberty 4 nc") || has("a3947") {
            Some(Self::Liberty4Nc)
        } else if has("r60i nc") || has("d1202c") {
            Some(Self::R60iNc)
        } else if has("life q30") || has("a3028") {
            Some(Self::LifeQ30)
        } else {
            None
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Liberty4Nc => "Liberty 4 NC",
            Self::R60iNc => "R60i NC",
            Self::LifeQ30 => "Life Q30",
        }
    }

    /// The RFCOMM service that accepts commands.
    pub const fn rfcomm_uuid(self) -> u128 {
        match self {
            Self::Liberty4Nc => 0x0CF12D31_FAC3_4553_BD80_D6832E7B3947,
            Self::R60iNc => 0x0CF12D31_FAC3_4553_BD80_D6832E71202C,
            // The standard serial port service.
            Self::LifeQ30 => 0x00001101_0000_1000_8000_00805F9B34FB,
        }
    }

    /// Battery levels run from 0 to this number.
    pub fn battery_steps(self) -> u8 {
        match self {
            Self::Liberty4Nc | Self::LifeQ30 => 5,
            Self::R60iNc => 10,
        }
    }

    /// Headphones have one battery instead of left, right and case.
    pub fn is_headphones(self) -> bool {
        self == Self::LifeQ30
    }

    pub fn has_ldac(self) -> bool {
        self != Self::LifeQ30
    }

    pub fn has_game_mode(self) -> bool {
        self == Self::Liberty4Nc
    }

    pub fn has_touch_lock(self) -> bool {
        self == Self::Liberty4Nc
    }
}

/// Packet direction headers
pub const HEADER_OUTBOUND: [u8; 5] = [0x08, 0xEE, 0x00, 0x00, 0x00];
pub const HEADER_INBOUND: [u8; 5] = [0x09, 0xFF, 0x00, 0x00, 0x01];

/// Verified A3947 (Liberty 4 NC) Command Opcodes
pub const CMD_REQUEST_STATE: [u8; 2] = [0x01, 0x01];
pub const CMD_REQUEST_LDAC: [u8; 2] = [0x01, 0x7F];
pub const CMD_SET_LDAC: [u8; 2] = [0x01, 0xFF];
pub const CMD_SET_SOUND_MODES: [u8; 2] = [0x06, 0x81];
pub const CMD_SET_GAMING_MODE_A3947: [u8; 2] = [0x10, 0x85];
pub const CMD_SET_SURROUND_SOUND: [u8; 2] = [0x02, 0x86];
pub const CMD_SET_SOUND_LEAK_COMP: [u8; 2] = [0x10, 0x86];
pub const CMD_SET_AUTO_PLAY_PAUSE: [u8; 2] = [0x01, 0x81];
pub const CMD_SET_TOUCH_LOCK: [u8; 2] = [0x04, 0x86];
pub const CMD_SET_EQ: [u8; 2] = [0x03, 0x87];
/// For models without HearID curves in the same command.
pub const CMD_SET_EQ_BASIC: [u8; 2] = [0x02, 0x81];
pub const CMD_SET_BUTTON_ACTION: [u8; 2] = [0x04, 0x81];
pub const CMD_RESET_BUTTONS: [u8; 2] = [0x04, 0x82];
pub const CMD_SET_BUTTON_ENABLED: [u8; 2] = [0x04, 0x83];

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("packet too short: expected at least {expected} bytes, got {actual}")]
    TooShort { expected: usize, actual: usize },
    #[error("invalid packet header")]
    InvalidHeader,
    #[error("checksum mismatch: expected 0x{expected:02X}, got 0x{actual:02X}")]
    ChecksumMismatch { expected: u8, actual: u8 },
    #[error("unexpected command response: [{0:02X}, {1:02X}]")]
    UnexpectedCommand(u8, u8),
    #[error("these earbuds answered in a format this app does not know yet, so nothing was changed")]
    UnexpectedLayout,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum AmbientSoundMode {
    NoiseCanceling = 0,
    Transparency = 1,
    Normal = 2,
}

impl From<u8> for AmbientSoundMode {
    fn from(v: u8) -> Self {
        match v {
            0 => Self::NoiseCanceling,
            1 => Self::Transparency,
            _ => Self::Normal,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum NoiseCancelingMode {
    Manual = 0,
    Adaptive = 1,
    Transportation = 2,
}

impl From<u8> for NoiseCancelingMode {
    fn from(v: u8) -> Self {
        match v {
            0 => Self::Manual,
            1 => Self::Adaptive,
            2 => Self::Transportation,
            _ => Self::Adaptive,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum TransparencyMode {
    FullyTransparent = 0,
    VocalMode = 1,
}

impl From<u8> for TransparencyMode {
    fn from(v: u8) -> Self {
        match v {
            0 => Self::FullyTransparent,
            _ => Self::VocalMode,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum TransportationMode {
    Plane = 0,
    Train = 1,
    Bus = 2,
    Car = 3,
}

impl From<u8> for TransportationMode {
    fn from(v: u8) -> Self {
        match v {
            0 => Self::Plane,
            1 => Self::Train,
            2 => Self::Bus,
            _ => Self::Car,
        }
    }
}

/// The R60i NC has these instead of travel modes. Used with `NoiseCancelingMode::Transportation`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum SceneMode {
    #[default]
    Transport = 0,
    Outdoor = 1,
    Indoor = 2,
}

impl From<u8> for SceneMode {
    fn from(v: u8) -> Self {
        match v {
            1 => Self::Outdoor,
            2 => Self::Indoor,
            _ => Self::Transport,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SoundModes {
    pub ambient_sound_mode: AmbientSoundMode,
    pub noise_canceling_mode: NoiseCancelingMode,
    /// 1..=5
    pub manual_nc_level: u8,
    /// 0..=5
    pub adaptive_nc_level: u8,
    pub transparency_mode: TransparencyMode,
    pub wind_noise_reduction: bool,
    pub environment_detection: bool,
    pub transportation_mode: TransportationMode,
    pub scene_mode: SceneMode,
    /// R60i NC only: keeps adjusting the chosen strength to the noise around.
    pub real_time_adaptive: bool,
}

impl Default for SoundModes {
    fn default() -> Self {
        Self {
            ambient_sound_mode: AmbientSoundMode::NoiseCanceling,
            noise_canceling_mode: NoiseCancelingMode::Adaptive,
            manual_nc_level: 5,
            adaptive_nc_level: 5,
            transparency_mode: TransparencyMode::FullyTransparent,
            wind_noise_reduction: false,
            environment_detection: true,
            transportation_mode: TransportationMode::Plane,
            scene_mode: SceneMode::default(),
            real_time_adaptive: false,
        }
    }
}

impl SoundModes {
    pub fn to_bytes(&self) -> [u8; 7] {
        let manual = self.manual_nc_level.clamp(1, 5);
        let adaptive = self.adaptive_nc_level.clamp(0, 5);
        let nc_byte = (manual << 4) | (adaptive & 0x0F);
        [
            self.ambient_sound_mode as u8,
            nc_byte,
            self.transparency_mode as u8,
            self.noise_canceling_mode as u8,
            u8::from(self.wind_noise_reduction),
            u8::from(self.environment_detection),
            self.transportation_mode as u8,
        ]
    }

    pub fn from_bytes(b: &[u8]) -> Result<Self, ProtocolError> {
        if b.len() < 7 {
            return Err(ProtocolError::TooShort {
                expected: 7,
                actual: b.len(),
            });
        }
        Ok(Self {
            ambient_sound_mode: AmbientSoundMode::from(b[0]),
            manual_nc_level: ((b[1] & 0xF0) >> 4).clamp(0, 5),
            adaptive_nc_level: (b[1] & 0x0F).clamp(0, 5),
            transparency_mode: TransparencyMode::from(b[2]),
            noise_canceling_mode: NoiseCancelingMode::from(b[3]),
            wind_noise_reduction: b[4] != 0,
            environment_detection: b[5] != 0,
            transportation_mode: TransportationMode::from(b[6]),
            scene_mode: SceneMode::default(),
            real_time_adaptive: false,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ButtonMappings {
    pub left_single: u8,
    pub right_single: u8,
    pub left_double: u8,
    pub right_double: u8,
    pub left_triple: u8,
    pub right_triple: u8,
    pub left_long: u8,
    pub right_long: u8,
}

impl Default for ButtonMappings {
    fn default() -> Self {
        Self {
            left_single: 0,  // VolumeUp
            right_single: 1, // VolumeDown
            left_double: 6,  // PlayPause
            right_double: 3, // NextSong
            left_triple: 2,  // PreviousSong
            right_triple: 5, // VoiceAssistant
            left_long: 4,    // AmbientSoundMode
            right_long: 4,   // AmbientSoundMode
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EarbudState {
    pub model: Model,
    pub connected: bool,
    pub device_name: String,
    pub bt_address: String,
    pub firmware_left: String,
    pub firmware_right: String,
    pub serial_number: String,
    /// Battery levels run from 0 to `battery_steps`
    pub battery_steps: u8,
    pub battery_left: u8,
    pub battery_right: u8,
    pub battery_case: u8,
    pub charging_left: bool,
    pub charging_right: bool,
    pub sound_modes: SoundModes,
    pub gaming_mode: bool,
    pub ldac_enabled: bool,
    pub surround_sound: bool,
    pub sound_leak_compensation: bool,
    pub auto_play_pause: bool,
    pub touch_lock: bool,
    pub dual_connections: bool,
    /// EQ preset ID (0x0000 = Soundcore Signature, 0xFEFE = Custom)
    pub eq_preset_id: u16,
    /// 8-band EQ gains in tenths of dB (-60..=60 => -6.0 dB .. +6.0 dB)
    pub eq_bands: [i16; 8],
    pub buttons: ButtonMappings,
}

impl Default for EarbudState {
    fn default() -> Self {
        Self {
            model: Model::default(),
            connected: false,
            device_name: String::new(),
            bt_address: String::new(),
            firmware_left: "--".to_string(),
            firmware_right: "--".to_string(),
            serial_number: "--".to_string(),
            battery_steps: Model::default().battery_steps(),
            battery_left: 0,
            battery_right: 0,
            battery_case: 0,
            charging_left: false,
            charging_right: false,
            sound_modes: SoundModes::default(),
            gaming_mode: false,
            ldac_enabled: false,
            surround_sound: false,
            sound_leak_compensation: false,
            auto_play_pause: false,
            touch_lock: false,
            dual_connections: false,
            eq_preset_id: 0,
            eq_bands: [0; 8],
            buttons: ButtonMappings::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InboundPacket {
    pub command: [u8; 2],
    pub body: Vec<u8>,
}

/// Additive 8-bit wrapping checksum used by Soundcore packets
pub fn calculate_checksum(data: &[u8]) -> u8 {
    data.iter().fold(0u8, |acc, &b| acc.wrapping_add(b))
}

/// Build an outbound Soundcore framed packet with header, length, and checksum
pub fn build_outbound_packet(command: [u8; 2], body: &[u8]) -> Vec<u8> {
    let total_len = (5 + 2 + 2 + body.len() + 1) as u16;
    let mut buf = Vec::with_capacity(total_len as usize);
    buf.extend_from_slice(&HEADER_OUTBOUND);
    buf.extend_from_slice(&command);
    buf.extend_from_slice(&total_len.to_le_bytes());
    buf.extend_from_slice(body);
    let checksum = calculate_checksum(&buf);
    buf.push(checksum);
    buf
}

/// Parse an inbound Soundcore framed packet (09 FF 00 00 00 ...)
pub fn parse_inbound_packet(raw: &[u8]) -> Result<InboundPacket, ProtocolError> {
    if raw.len() < 10 {
        return Err(ProtocolError::TooShort {
            expected: 10,
            actual: raw.len(),
        });
    }
    if raw[..4] != [0x09, 0xFF, 0x00, 0x00] {
        return Err(ProtocolError::InvalidHeader);
    }
    let command = [raw[5], raw[6]];
    let total_len = u16::from_le_bytes([raw[7], raw[8]]) as usize;
    if total_len < 10 || raw.len() < total_len {
        return Err(ProtocolError::TooShort {
            expected: total_len.max(10),
            actual: raw.len(),
        });
    }
    let expected_cs = calculate_checksum(&raw[..total_len - 1]);
    let actual_cs = raw[total_len - 1];
    if expected_cs != actual_cs {
        return Err(ProtocolError::ChecksumMismatch {
            expected: expected_cs,
            actual: actual_cs,
        });
    }
    let body = raw[9..total_len - 1].to_vec();
    Ok(InboundPacket { command, body })
}

/// Takes the first complete packet out of a stream of received bytes. Skips anything that is not one,
/// and leaves a packet that is still arriving in place.
pub fn take_packet(received: &mut Vec<u8>) -> Option<InboundPacket> {
    loop {
        let start = received
            .windows(HEADER_INBOUND.len())
            .position(|w| w == HEADER_INBOUND)?;
        received.drain(..start);
        if received.len() < 9 {
            return None;
        }
        let total_len = u16::from_le_bytes([received[7], received[8]]) as usize;
        if total_len >= 10 && received.len() < total_len {
            return None;
        }
        if let Ok(packet) = parse_inbound_packet(received) {
            received.drain(..total_len);
            return Some(packet);
        }
        // Not a valid packet after all: look for the next header.
        received.drain(..1);
    }
}

/// Parse the A3947 State Update packet body (response to CMD_REQUEST_STATE [0x01, 0x01])
/// Layout verified against Liberty 4 NC firmware captures.
pub fn parse_a3947_state_body(body: &[u8], state: &mut EarbudState) -> Result<(), ProtocolError> {
    // Minimum required length through touch_lock / low_battery_prompt
    if body.len() < 147 {
        return Err(ProtocolError::TooShort {
            expected: 147,
            actual: body.len(),
        });
    }

    // [0..2]: TwsStatus (host_device, is_connected)
    // [2..6]: DualBattery: left_level, right_level, left_charging, right_charging
    state.battery_left = body[2].min(5);
    state.battery_right = body[3].min(5);
    state.charging_left = body[4] != 0;
    state.charging_right = body[5] != 0;

    // [6..11]: Left FW (5 ASCII bytes), [11..16]: Right FW (5 ASCII bytes)
    state.firmware_left = String::from_utf8_lossy(&body[6..11]).trim().to_string();
    state.firmware_right = String::from_utf8_lossy(&body[11..16]).trim().to_string();

    // [16..32]: Serial number (16 ASCII bytes)
    state.serial_number = String::from_utf8_lossy(&body[16..32]).trim().to_string();

    // [37..39]: EQ preset ID (u16 LE), [39..47]: 8-band EQ gains (byte - 120 = dB * 10)
    if body.len() >= 47 {
        state.eq_preset_id = u16::from_le_bytes([body[37], body[38]]);
        for i in 0..8 {
            state.eq_bands[i] = (body[39 + i] as i16 - 120).clamp(-60, 60);
        }
    }

    // [109..125]: 8 button pairs [enabled_flags, action_nibble]
    // Order: L-Single, R-Single, L-Double, R-Double, L-Long, R-Long, L-Triple, R-Triple
    if body.len() >= 125 {
        state.buttons = ButtonMappings {
            left_single: body[110] & 0x0F,
            right_single: body[112] & 0x0F,
            left_double: body[114] & 0x0F,
            right_double: body[116] & 0x0F,
            left_long: body[118] & 0x0F,
            right_long: body[120] & 0x0F,
            left_triple: body[122] & 0x0F,
            right_triple: body[124] & 0x0F,
        };
    }

    // Exact byte offsets verified against known-good A3947 capture (158 bytes):
    //   [126..133]: SoundModes (7 bytes)
    //   [139]:      CaseBatteryLevel (0..=5)
    //   [141]:      SoundLeakCompensation
    //   [143]:      GamingMode
    //   [144]:      TouchTone
    //   [147]:      DualConnectionsEnabled
    //   [148]:      SurroundSound
    //   [149..152]: LimitHighVolume (3 bytes)
    //   [152]:      AutoPlayPause
    //   [153]:      WearingTone
    //   [154..156]: AutoPowerOff (2 bytes)
    //   [156]:      TouchLock
    //   [157]:      LowBatteryPrompt
    if body.len() >= 133 {
        state.sound_modes = SoundModes::from_bytes(&body[126..133])?;
    }
    if body.len() >= 140 {
        state.battery_case = body[139].min(5);
    }
    if body.len() >= 142 {
        state.sound_leak_compensation = body[141] != 0;
    }
    if body.len() >= 144 {
        state.gaming_mode = body[143] != 0;
    }
    if body.len() >= 149 {
        state.dual_connections = body[147] != 0;
        state.surround_sound = body[148] != 0;
    }
    if body.len() >= 153 {
        state.auto_play_pause = body[152] != 0;
    }
    if body.len() >= 157 {
        state.touch_lock = body[156] != 0;
    }

    Ok(())
}

/// Command packet builders
pub fn cmd_request_state() -> Vec<u8> {
    build_outbound_packet(CMD_REQUEST_STATE, &[])
}

pub fn cmd_request_ldac_state() -> Vec<u8> {
    build_outbound_packet(CMD_REQUEST_LDAC, &[])
}

pub fn cmd_set_ldac(enabled: bool) -> Vec<u8> {
    build_outbound_packet(CMD_SET_LDAC, &[u8::from(enabled)])
}

pub fn cmd_set_gaming_mode(enabled: bool) -> Vec<u8> {
    build_outbound_packet(CMD_SET_GAMING_MODE_A3947, &[u8::from(enabled)])
}

pub fn cmd_set_sound_modes(modes: &SoundModes) -> Vec<u8> {
    build_outbound_packet(CMD_SET_SOUND_MODES, &modes.to_bytes())
}

pub fn cmd_set_surround_sound(enabled: bool) -> Vec<u8> {
    build_outbound_packet(CMD_SET_SURROUND_SOUND, &[u8::from(enabled)])
}

pub fn cmd_set_sound_leak_compensation(enabled: bool) -> Vec<u8> {
    build_outbound_packet(CMD_SET_SOUND_LEAK_COMP, &[u8::from(enabled)])
}

pub fn cmd_set_auto_play_pause(enabled: bool) -> Vec<u8> {
    build_outbound_packet(CMD_SET_AUTO_PLAY_PAUSE, &[u8::from(enabled)])
}

pub fn cmd_set_touch_lock(enabled: bool) -> Vec<u8> {
    build_outbound_packet(CMD_SET_TOUCH_LOCK, &[u8::from(enabled)])
}

/// Build A3947 93-byte Set Equalizer Configuration packet (Command [0x03, 0x87])
pub fn cmd_set_equalizer(preset_id: u16, bands_db_tenths: &[i16; 8]) -> Vec<u8> {
    let mut eq10 = [120u8; 10];
    for i in 0..8 {
        eq10[i] = (bands_db_tenths[i].clamp(-60, 60) + 120) as u8;
    }
    let mut drc10 = eq10;
    drc10[9] = 0;

    let mut body = Vec::with_capacity(93);
    body.extend_from_slice(&preset_id.to_le_bytes()); // [0..2] preset id
    body.extend_from_slice(&[0x00, 0x00]);            // [2..4] hear_id music type
    body.extend_from_slice(&eq10);                    // [4..14] left EQ
    body.extend_from_slice(&eq10);                    // [14..24] right EQ
    body.extend_from_slice(&[0, 0, 0]);               // [24..27] unknown + hear_id disabled (0)
    body.extend_from_slice(&[120u8; 10]);             // [27..37] hear_id left
    body.extend_from_slice(&[120u8; 10]);             // [37..47] hear_id right
    body.extend_from_slice(&[0, 0, 0, 0]);            // [47..51] hear_id time
    body.push(0);                                     // [51] hear_id type
    body.extend_from_slice(&[120u8; 10]);             // [52..62] custom hear_id left
    body.extend_from_slice(&[120u8; 10]);             // [62..72] custom hear_id right
    body.extend_from_slice(&drc10);                   // [72..82] active left DRC
    body.extend_from_slice(&drc10);                   // [82..92] active right DRC
    body.push(0);                                     // [92] trailing 0
    build_outbound_packet(CMD_SET_EQ, &body)
}

/// Set touch control action: side (0=Left, 1=Right), button_id (2=Single, 0=Double, 5=Triple, 1=Long)
pub fn cmd_set_button_action(side: u8, button_id: u8, action_id: u8) -> Vec<u8> {
    build_outbound_packet(CMD_SET_BUTTON_ACTION, &[side, button_id, action_id])
}

pub fn cmd_set_button_enabled(side: u8, button_id: u8, enabled: bool) -> Vec<u8> {
    build_outbound_packet(CMD_SET_BUTTON_ENABLED, &[side, button_id, u8::from(enabled)])
}

pub fn cmd_reset_buttons() -> Vec<u8> {
    build_outbound_packet(CMD_RESET_BUTTONS, &[])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_supported_models_by_name() {
        let model = Model::from_device_name;
        assert_eq!(model("soundcore Liberty 4 NC"), Some(Model::Liberty4Nc));
        assert_eq!(model("soundcore R60i NC"), Some(Model::R60iNc));
        assert_eq!(model("Soundcore Life Q30"), Some(Model::LifeQ30));
        assert_eq!(model("soundcore R50i NC"), None);
        assert_eq!(model("Soundcore Space One"), None);
        assert_eq!(model("soundcore Liberty 4"), None);
    }

    fn inbound(command: [u8; 2], body: &[u8]) -> Vec<u8> {
        let mut packet = build_outbound_packet(command, body);
        packet[..5].copy_from_slice(&HEADER_INBOUND);
        packet.pop();
        packet.push(calculate_checksum(&packet));
        packet
    }

    #[test]
    fn takes_packets_from_a_stream() {
        let first = inbound([0x06, 0x81], &[]);
        let second = inbound([0x01, 0x01], &[1, 2, 3]);
        let mut damaged = inbound([0x01, 0x03], &[9, 9]);
        damaged[9] = 8;

        let mut received = vec![0xAA, 0x09];
        received.extend_from_slice(&first);
        received.extend_from_slice(&damaged);
        received.extend_from_slice(&second[..6]);
        assert_eq!(take_packet(&mut received).unwrap().command, [0x06, 0x81]);
        assert_eq!(take_packet(&mut received), None);

        received.extend_from_slice(&second[6..]);
        let packet = take_packet(&mut received).unwrap();
        assert_eq!((packet.command, packet.body), ([0x01, 0x01], vec![1, 2, 3]));
        assert_eq!(take_packet(&mut received), None);
        assert!(received.is_empty());
    }

    #[test]
    fn test_known_good_a3947_state_packet() {
        let body: Vec<u8> = vec![
            1, 1, 2, 4, 0, 0, 48, 53, 46, 56, 56, 48, 53, 46, 56, 56, 51, 57, 52, 55, 66, 54, 54,
            50, 70, 68, 67, 67, 69, 69, 69, 56, 48, 48, 46, 48, 48, 254, 254, 120, 120, 120, 120,
            120, 120, 120, 120, 120, 120, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0, 1,
            112, 117, 140, 148, 150, 142, 134, 131, 60, 60, 112, 117, 140, 148, 150, 142, 134, 131,
            60, 60, 104, 100, 34, 64, 0, 112, 117, 140, 148, 150, 142, 134, 131, 60, 60, 112, 117,
            140, 148, 150, 142, 134, 131, 60, 60, 0, 0, 18, 17, 102, 17, 101, 17, 50, 17, 51, 17,
            68, 17, 68, 0, 33, 0, 32, 0x35, 0, 0x50, 1, 0, 1, 1, 3, 0, 0, 0, 0, 255, 1, 2, 49, 1,
            0, 0, 1, 0, 0, 1, 0, 1, 80, 1, 0, 0, 1, 1, 1, 1, 255,
        ];
        let mut state = EarbudState::default();
        parse_a3947_state_body(&body, &mut state).unwrap();
        assert_eq!(state.battery_left, 2);
        assert_eq!(state.battery_right, 4);
        assert_eq!(state.battery_case, 2);
        assert_eq!(
            state.sound_modes.ambient_sound_mode,
            AmbientSoundMode::NoiseCanceling
        );
        assert_eq!(state.sound_modes.manual_nc_level, 5);
        assert!(!state.gaming_mode);
        assert!(state.touch_lock);

        let pkt = cmd_set_gaming_mode(true);
        assert_eq!(pkt[..7], [0x08, 0xEE, 0x00, 0x00, 0x00, 0x10, 0x85]);
        assert_eq!(pkt[9], 1);
    }
}
