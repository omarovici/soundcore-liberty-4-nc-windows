//! soundcore R60i NC (D1202C).
//!
//! Same packet framing as the Liberty 4 NC, but a different state layout, and several settings share
//! one packet with values we do not control. So every write starts from what the earbuds last
//! reported and changes only the bytes it means to change.
//!
//! Layout facts come from captures and notes published by the OpenSCQ30 project.

use crate::protocol::{
    build_outbound_packet, AmbientSoundMode, ButtonMappings, EarbudState, NoiseCancelingMode,
    ProtocolError, SceneMode, SoundModes, TransparencyMode, CMD_SET_BUTTON_ACTION, CMD_SET_EQ,
    CMD_SET_SOUND_MODES,
};

const CMD_SET_SURROUND: [u8; 2] = [0x10, 0x81];

/// Everything up to and including the surround sound mode. Later bytes are not understood.
const STATE_LEN: usize = 139;

const TWS_CONNECTED: usize = 1;
const BATTERY_LEFT: usize = 2;
const BATTERY_RIGHT: usize = 3;
const CHARGING_LEFT: usize = 4;
const CHARGING_RIGHT: usize = 5;
const FIRMWARE_LEFT: std::ops::Range<usize> = 6..11;
const FIRMWARE_RIGHT: std::ops::Range<usize> = 11..16;
const SERIAL: std::ops::Range<usize> = 16..32;
const BATTERY_CASE: usize = 37;
const EQ_PRESET: std::ops::Range<usize> = 38..40;
const EQ_LEFT: std::ops::Range<usize> = 40..50;
const EQ_RIGHT: std::ops::Range<usize> = 50..60;
/// HearID curves, timestamp and type. Sent back unchanged with every equalizer change.
const HEAR_ID: std::ops::Range<usize> = 62..107;
const HEAR_ID_GENRE: std::ops::Range<usize> = 107..109;
const BUTTONS: std::ops::Range<usize> = 110..118;
const SOUND_MODES: std::ops::Range<usize> = 119..127;
const LDAC: usize = 130;
const DUAL_CONNECTIONS: usize = 131;
const SURROUND: usize = 137;
const SURROUND_MODE: usize = 138;

/// Position in `BUTTONS` is `2 * index in this list + side`.
const BUTTON_IDS: [u8; 4] = [2, 0, 5, 1];

/// The last state the earbuds reported, kept in their own format.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot([u8; STATE_LEN]);

impl Snapshot {
    /// Refuses anything that does not look like this model, so that a firmware with another layout
    /// can never make us write bytes to the wrong setting.
    pub fn parse(body: &[u8]) -> Result<Self, ProtocolError> {
        let bytes: [u8; STATE_LEN] = body
            .get(..STATE_LEN)
            .and_then(|b| b.try_into().ok())
            .ok_or(ProtocolError::TooShort {
                expected: STATE_LEN,
                actual: body.len(),
            })?;
        let modes = &bytes[SOUND_MODES];
        let plausible = bytes[FIRMWARE_LEFT.start..SERIAL.end]
            .iter()
            .all(|b| b.is_ascii_graphic() || matches!(b, 0 | b' '))
            && modes[0] <= 2
            && modes[2] <= 1
            && modes[3] <= 2
            && modes[6] <= 2
            && modes[7] <= 1
            && bytes[LDAC] <= 1
            && bytes[DUAL_CONNECTIONS] <= 1
            && bytes[SURROUND] <= 1;
        if plausible {
            Ok(Self(bytes))
        } else {
            Err(ProtocolError::UnexpectedLayout)
        }
    }

    pub fn write_to(&self, state: &mut EarbudState) {
        let b = &self.0;
        let text = |range: std::ops::Range<usize>| {
            String::from_utf8_lossy(&b[range])
                .trim_matches(['\0', ' '])
                .to_string()
        };
        // Reported as 0 to 9, where 0 still means some charge is left.
        let battery = |raw: u8| raw.saturating_add(1).min(10);
        state.battery_left = battery(b[BATTERY_LEFT]);
        state.battery_right = battery(b[BATTERY_RIGHT]);
        state.battery_case = battery(b[BATTERY_CASE]);
        state.charging_left = b[CHARGING_LEFT] == 1;
        state.charging_right = b[CHARGING_RIGHT] == 1;
        state.firmware_left = text(FIRMWARE_LEFT);
        state.firmware_right = text(FIRMWARE_RIGHT);
        state.serial_number = text(SERIAL);

        state.eq_preset_id = u16::from_le_bytes([b[EQ_PRESET.start], b[EQ_PRESET.start + 1]]);
        for (gain, raw) in state.eq_bands.iter_mut().zip(&b[EQ_LEFT]) {
            *gain = (i16::from(*raw) - 120).clamp(-60, 60);
        }

        let m = &b[SOUND_MODES];
        state.sound_modes = SoundModes {
            ambient_sound_mode: AmbientSoundMode::from(m[0]),
            manual_nc_level: (m[1] >> 4).clamp(1, 5),
            adaptive_nc_level: m[1] & 0x0F,
            transparency_mode: TransparencyMode::from(m[2]),
            noise_canceling_mode: NoiseCancelingMode::from(m[3]),
            wind_noise_reduction: m[4] & 1 != 0,
            scene_mode: SceneMode::from(m[6]),
            real_time_adaptive: m[7] != 0,
            ..SoundModes::default()
        };

        let action = |index: usize| self.button_action(index);
        state.buttons = ButtonMappings {
            left_single: action(0),
            right_single: action(1),
            left_double: action(2),
            right_double: action(3),
            left_triple: action(4),
            right_triple: action(5),
            left_long: action(6),
            right_long: action(7),
        };

        state.ldac_enabled = b[LDAC] != 0;
        state.dual_connections = b[DUAL_CONNECTIONS] != 0;
        state.surround_sound = b[SURROUND] != 0;
        // This model has neither.
        state.gaming_mode = false;
        state.touch_lock = false;
    }

    /// One byte holds two actions: the low half while both earbuds are in use, the high half while
    /// only one is.
    fn button_action(&self, index: usize) -> u8 {
        let both = self.0[BUTTONS][index];
        match if self.0[TWS_CONNECTED] != 0 { both & 0x0F } else { both >> 4 } {
            0x0F => 0xFF,
            action => action,
        }
    }

    pub fn set_sound_modes(&self, modes: &SoundModes) -> (Self, Vec<u8>) {
        let mut next = self.clone();
        let m = &mut next.0[SOUND_MODES];
        m[0] = modes.ambient_sound_mode as u8;
        // The low half is the strength the earbuds measured for Adaptive.
        m[1] = (modes.manual_nc_level.clamp(1, 5) << 4) | (m[1] & 0x0F);
        m[2] = modes.transparency_mode as u8;
        m[3] = modes.noise_canceling_mode as u8;
        // Bit 1 means "wind detected". It is a reading, so it is not sent back as a setting.
        m[4] = u8::from(modes.wind_noise_reduction);
        m[6] = modes.scene_mode as u8;
        m[7] = u8::from(modes.real_time_adaptive);
        let packet = build_outbound_packet(CMD_SET_SOUND_MODES, m);
        (next, packet)
    }

    /// Choosing an equalizer also turns surround sound off: the earbuds use one or the other.
    pub fn set_equalizer(&self, preset_id: u16, bands: &[i16; 8]) -> (Self, Vec<u8>) {
        let mut next = self.clone();
        next.0[EQ_PRESET].copy_from_slice(&preset_id.to_le_bytes());
        for (raw, gain) in next.0[EQ_LEFT].iter_mut().zip(bands) {
            *raw = (gain.clamp(&-60, &60) + 120) as u8;
        }
        next.finish_equalizer()
    }

    /// This model has no "surround off" command. Like the official app, send the equalizer again.
    pub fn set_surround(&self, enabled: bool) -> (Self, Vec<u8>) {
        if !enabled {
            return self.clone().finish_equalizer();
        }
        let mut next = self.clone();
        next.0[SURROUND] = 1;
        let packet = build_outbound_packet(CMD_SET_SURROUND, &[1, 0, next.0[SURROUND_MODE]]);
        (next, packet)
    }

    fn finish_equalizer(mut self) -> (Self, Vec<u8>) {
        // Only the first eight of ten bands can be adjusted. Both sides must get the same curve,
        // or the balance shifts to one ear.
        self.0[EQ_LEFT.start + 8] = 120;
        self.0[EQ_LEFT.start + 9] = 0;
        self.0.copy_within(EQ_LEFT, EQ_RIGHT.start);
        self.0[SURROUND] = 0;

        let b = &self.0;
        let mut body = Vec::with_capacity(114);
        body.extend_from_slice(&b[EQ_PRESET]);
        body.extend_from_slice(&b[HEAR_ID_GENRE]);
        body.extend_from_slice(&b[EQ_LEFT]);
        body.extend_from_slice(&b[EQ_RIGHT]);
        body.extend_from_slice(&[0, 0, 0]); // two unknown bytes, then HearID off
        body.extend_from_slice(&b[HEAR_ID]);
        // The curve to play, as 16-bit values.
        for &gain in b[EQ_LEFT].iter().chain(&b[EQ_RIGHT]) {
            body.extend_from_slice(&[gain, 0]);
        }
        body.extend_from_slice(&[0, 0]);
        let packet = build_outbound_packet(CMD_SET_EQ, &body);
        (self, packet)
    }

    /// `action_id` 0xFF means the gesture does nothing.
    pub fn set_button(&self, side: u8, button_id: u8, action_id: u8) -> Option<(Self, Vec<u8>)> {
        let gesture = BUTTON_IDS.iter().position(|&id| id == button_id)?;
        if side > 1 {
            return None;
        }
        let mut next = self.clone();
        let both_in_use = self.0[TWS_CONNECTED] != 0;
        let byte = &mut next.0[BUTTONS][gesture * 2 + usize::from(side)];
        let action = action_id & 0x0F;
        *byte = if both_in_use {
            (*byte & 0xF0) | action
        } else {
            (action << 4) | (*byte & 0x0F)
        };
        let packet = build_outbound_packet(CMD_SET_BUTTON_ACTION, &[side, button_id, *byte]);
        Some((next, packet))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// State reported by an R60i NC on firmware 04.89, from OpenSCQ30 issue 311. Serial replaced.
    #[rustfmt::skip]
    const CAPTURE: [u8; 152] = [
        1, 1, 9, 9, 0, 0, 48, 52, 46, 56, 57, 48, 52, 46, 56, 57,
        48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48, 48,
        48, 52, 46, 56, 57, 9, 254, 254,
        131, 140, 136, 128, 121, 123, 136, 151, 120, 120,
        255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 255, 0,
        255, 255, 255, 255, 255, 255, 255, 255, 255, 0,
        255, 255, 255, 255, 255, 255, 255, 255, 255, 0,
        0, 0, 0, 0, 0,
        255, 255, 255, 255, 255, 255, 255, 255, 255, 0,
        255, 255, 255, 255, 255, 255, 255, 255, 255, 0,
        0, 0, 10,
        241, 240, 102, 102, 244, 244, 66, 67, 51,
        0, 65, 1, 0, 1, 0, 0, 0, 50,
        1, 1, 0, 1, 1, 3, 0, 95, 0, 0, 0,
        1, 0, 0, 0, 0, 0, 0, 0, 255, 255, 255, 255, 255,
    ];

    fn snapshot_with(change: impl Fn(&mut [u8; 152])) -> Snapshot {
        let mut body = CAPTURE;
        change(&mut body);
        Snapshot::parse(&body).unwrap()
    }

    fn state_of(snapshot: &Snapshot) -> EarbudState {
        let mut state = EarbudState::default();
        snapshot.write_to(&mut state);
        state
    }

    fn body(packet: &[u8]) -> &[u8] {
        &packet[9..packet.len() - 1]
    }

    #[test]
    fn reads_a_real_capture() {
        let state = state_of(&Snapshot::parse(&CAPTURE).unwrap());
        assert_eq!(
            (state.battery_left, state.battery_right, state.battery_case),
            (10, 10, 10)
        );
        assert_eq!(state.firmware_left, "04.89");
        assert_eq!(state.firmware_right, "04.89");
        assert_eq!(state.serial_number, "0000000000000000");
        assert_eq!(state.eq_preset_id, 0xFEFE);
        assert_eq!(state.eq_bands, [11, 20, 16, 8, 1, 3, 16, 31]);
        let m = state.sound_modes;
        assert_eq!(m.ambient_sound_mode, AmbientSoundMode::NoiseCanceling);
        assert_eq!(m.noise_canceling_mode, NoiseCancelingMode::Manual);
        assert_eq!(m.manual_nc_level, 4);
        assert_eq!(m.transparency_mode, TransparencyMode::VocalMode);
        assert!(m.wind_noise_reduction);
        assert_eq!((state.buttons.left_single, state.buttons.right_single), (1, 0));
        assert_eq!((state.buttons.left_triple, state.buttons.right_triple), (4, 4));
        assert_eq!((state.buttons.left_long, state.buttons.right_long), (2, 3));
        assert!(state.dual_connections);
        assert!(!state.ldac_enabled);
        assert!(!state.surround_sound);
    }

    #[test]
    fn rejects_short_and_unfamiliar_states() {
        assert!(matches!(
            Snapshot::parse(&CAPTURE[..138]),
            Err(ProtocolError::TooShort { .. })
        ));
        // One extra byte in the middle, as another firmware might send.
        let mut shifted = CAPTURE.to_vec();
        shifted.insert(100, 0);
        assert!(matches!(
            Snapshot::parse(&shifted),
            Err(ProtocolError::UnexpectedLayout)
        ));
    }

    #[test]
    fn sound_modes_keep_bytes_we_do_not_own() {
        let snapshot = snapshot_with(|b| {
            b[SOUND_MODES].copy_from_slice(&[0, 0x52, 0, 1, 0b11, 7, 2, 1]);
        });
        let mut modes = state_of(&snapshot).sound_modes;
        modes.ambient_sound_mode = AmbientSoundMode::Transparency;
        modes.manual_nc_level = 3;
        let (next, packet) = snapshot.set_sound_modes(&modes);
        assert_eq!(packet[5..7], [0x06, 0x81]);
        // Adaptive strength (2) and the unknown 7 survive; "wind detected" goes.
        assert_eq!(body(&packet), [1, 0x32, 0, 1, 1, 7, 2, 1]);
        assert_eq!(state_of(&next).sound_modes, modes);

        assert!(modes.real_time_adaptive);
        modes.real_time_adaptive = false;
        let (next, packet) = next.set_sound_modes(&modes);
        assert_eq!(body(&packet), [1, 0x32, 0, 1, 1, 7, 2, 0]);
        assert!(!state_of(&next).sound_modes.real_time_adaptive);
    }

    #[test]
    fn equalizer_sends_one_curve_to_both_ears_and_keeps_hear_id() {
        let snapshot = snapshot_with(|b| {
            b[HEAR_ID.start] = 77;
            b[HEAR_ID_GENRE].copy_from_slice(&[3, 4]);
            b[SURROUND] = 1;
        });
        let bands = [40, 10, 20, 20, 40, 40, 40, 20];
        let (next, packet) = snapshot.set_equalizer(1, &bands);
        let sent = body(&packet);
        let curve = [160, 130, 140, 140, 160, 160, 160, 140, 120, 0];
        assert_eq!(packet[5..7], [0x03, 0x87]);
        assert_eq!(sent.len(), 114);
        assert_eq!(sent[..4], [1, 0, 3, 4]);
        assert_eq!(sent[4..14], curve);
        assert_eq!(sent[14..24], curve);
        assert_eq!(sent[24..28], [0, 0, 0, 77]);
        for (i, gain) in curve.iter().chain(&curve).enumerate() {
            assert_eq!(sent[72 + i * 2..74 + i * 2], [*gain, 0]);
        }
        assert_eq!(sent[112..], [0, 0]);
        let state = state_of(&next);
        assert_eq!(state.eq_bands, bands);
        assert!(!state.surround_sound);
    }

    #[test]
    fn surround_keeps_its_mode_and_turns_off_through_the_equalizer() {
        let snapshot = snapshot_with(|b| b[SURROUND_MODE] = 3);
        let (on, packet) = snapshot.set_surround(true);
        assert_eq!(packet[5..7], [0x10, 0x81]);
        assert_eq!(body(&packet), [1, 0, 3]);
        assert!(state_of(&on).surround_sound);

        let (off, packet) = on.set_surround(false);
        assert_eq!(packet[5..7], [0x03, 0x87]);
        assert_eq!(body(&packet)[..2], [254, 254]);
        assert_eq!(body(&packet)[4..14], body(&packet)[14..24]);
        assert!(!state_of(&off).surround_sound);
        assert_eq!(state_of(&off).eq_bands, state_of(&snapshot).eq_bands);
    }

    #[test]
    fn buttons_change_only_the_half_in_use() {
        let both = Snapshot::parse(&CAPTURE).unwrap();
        // Left hold is 66 = 0x42: 2 with both earbuds, 4 with one.
        let (next, packet) = both.set_button(0, 1, 5).unwrap();
        assert_eq!(packet[5..7], [0x04, 0x81]);
        assert_eq!(body(&packet), [0, 1, 0x45]);
        assert_eq!(state_of(&next).buttons.left_long, 5);

        let one = snapshot_with(|b| b[TWS_CONNECTED] = 0);
        assert_eq!(state_of(&one).buttons.left_long, 4);
        let (next, packet) = one.set_button(1, 0, 0xFF).unwrap();
        assert_eq!(body(&packet), [1, 0, 0xF6]);
        assert_eq!(state_of(&next).buttons.right_double, 0xFF);

        assert!(both.set_button(2, 1, 0).is_none());
        assert!(both.set_button(0, 9, 0).is_none());
    }
}
