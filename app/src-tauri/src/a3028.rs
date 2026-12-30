//! Life Q30 (A3028). Headphones with one battery, three kinds of noise cancelling, and no levels,
//! wind reduction, touch settings or surround sound.
//!
//! The layout was documented by the OpenSCQ30 project (https://github.com/Oppzippy/OpenSCQ30).

use crate::protocol::{
    build_outbound_packet, AmbientSoundMode, EarbudState, NoiseCancelingMode, ProtocolError,
    SceneMode, SoundModes, CMD_SET_EQ_BASIC, CMD_SET_SOUND_MODES,
};

/// Newer firmware sends more than this. The rest is not used.
const STATE_LEN: usize = 60;

const BATTERY: usize = 0;
const CHARGING: usize = 1;
const EQ_PRESET: std::ops::Range<usize> = 2..4;
const EQ_BANDS: std::ops::Range<usize> = 4..12;
/// Ambient sound, noise cancelling, transparency, custom strength.
const SOUND_MODES: std::ops::Range<usize> = 35..39;
const FIRMWARE: std::ops::Range<usize> = 39..44;
const SERIAL: std::ops::Range<usize> = 44..60;

/// The last state the headphones reported, kept in their own format.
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
        let plausible = bytes[FIRMWARE.start..SERIAL.end]
            .iter()
            .all(|b| b.is_ascii_graphic() || matches!(b, 0 | b' '))
            && bytes[CHARGING] <= 1
            && modes[0] <= 2
            && modes[1] <= 3
            && modes[2] <= 1;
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
        // One battery. The interface reads it from the left side.
        state.battery_left = b[BATTERY];
        state.battery_right = 0;
        state.battery_case = 0;
        state.charging_left = b[CHARGING] == 1;
        state.charging_right = false;
        state.firmware_left = text(FIRMWARE);
        state.firmware_right = String::new();
        state.serial_number = text(SERIAL);

        state.eq_preset_id = u16::from_le_bytes([b[EQ_PRESET.start], b[EQ_PRESET.start + 1]]);
        for (gain, raw) in state.eq_bands.iter_mut().zip(&b[EQ_BANDS]) {
            *gain = (i16::from(*raw) - 120).clamp(-60, 60);
        }

        let m = &b[SOUND_MODES];
        state.sound_modes = SoundModes {
            ambient_sound_mode: AmbientSoundMode::from(m[0]),
            noise_canceling_mode: NoiseCancelingMode::Transportation,
            scene_mode: SceneMode::from(m[1]),
            ..SoundModes::default()
        };

        // This model has none of these.
        state.ldac_enabled = false;
        state.dual_connections = false;
        state.surround_sound = false;
        state.gaming_mode = false;
        state.touch_lock = false;
    }

    pub fn set_sound_modes(&self, modes: &SoundModes) -> (Self, Vec<u8>) {
        let mut next = self.clone();
        let m = &mut next.0[SOUND_MODES];
        m[0] = modes.ambient_sound_mode as u8;
        // Changing this in another mode would switch noise cancelling on while the headphones still
        // report the other mode.
        if modes.ambient_sound_mode == AmbientSoundMode::NoiseCanceling {
            m[1] = modes.scene_mode as u8;
        }
        let packet = build_outbound_packet(CMD_SET_SOUND_MODES, m);
        (next, packet)
    }

    pub fn set_equalizer(&self, preset_id: u16, bands: &[i16; 8]) -> (Self, Vec<u8>) {
        let mut next = self.clone();
        next.0[EQ_PRESET].copy_from_slice(&preset_id.to_le_bytes());
        for (raw, gain) in next.0[EQ_BANDS].iter_mut().zip(bands) {
            *raw = (gain.clamp(&-60, &60) + 120) as u8;
        }
        let packet =
            build_outbound_packet(CMD_SET_EQ_BASIC, &next.0[EQ_PRESET.start..EQ_BANDS.end]);
        (next, packet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Transparency, with Indoor as the last noise cancelling and a value of 9 we do not use.
    fn body() -> Vec<u8> {
        let mut b = vec![0; STATE_LEN];
        b[..4].copy_from_slice(&[4, 1, 0xFE, 0xFE]);
        b[EQ_BANDS].copy_from_slice(&[60, 180, 143, 160, 142, 180, 116, 136]);
        b[SOUND_MODES].copy_from_slice(&[1, 2, 1, 9]);
        b[FIRMWARE].copy_from_slice(b"02.30");
        b[SERIAL].copy_from_slice(b"0000000000000000");
        b.extend([0, 1, 1, 1, 0, 1, 1]); // What newer firmware adds
        b
    }

    fn state_of(snapshot: &Snapshot) -> EarbudState {
        let mut state = EarbudState::default();
        snapshot.write_to(&mut state);
        state
    }

    #[test]
    fn reads_the_state() {
        let state = state_of(&Snapshot::parse(&body()).unwrap());
        assert_eq!((state.battery_left, state.charging_left), (4, true));
        assert_eq!(state.firmware_left, "02.30");
        assert_eq!(state.eq_preset_id, 0xFEFE);
        assert_eq!(state.eq_bands, [-60, 60, 23, 40, 22, 60, -4, 16]);
        assert_eq!(state.sound_modes.ambient_sound_mode, AmbientSoundMode::Transparency);
        assert_eq!(state.sound_modes.scene_mode, SceneMode::Indoor);
    }

    #[test]
    fn rejects_short_and_unfamiliar_states() {
        assert!(matches!(
            Snapshot::parse(&body()[..59]),
            Err(ProtocolError::TooShort { .. })
        ));
        let mut shifted = body();
        shifted.insert(20, 0);
        assert!(matches!(
            Snapshot::parse(&shifted),
            Err(ProtocolError::UnexpectedLayout)
        ));
    }

    #[test]
    fn noise_cancelling_kind_changes_only_while_it_is_on() {
        let snapshot = Snapshot::parse(&body()).unwrap();
        let mut modes = state_of(&snapshot).sound_modes;
        modes.scene_mode = SceneMode::Outdoor;
        let (_, packet) = snapshot.set_sound_modes(&modes);
        assert_eq!(packet[5..7], [0x06, 0x81]);
        assert_eq!(packet[9..packet.len() - 1], [1, 2, 1, 9]);

        modes.ambient_sound_mode = AmbientSoundMode::NoiseCanceling;
        let (next, packet) = snapshot.set_sound_modes(&modes);
        assert_eq!(packet[9..packet.len() - 1], [0, 1, 1, 9]);
        assert_eq!(state_of(&next).sound_modes, modes);
    }

    #[test]
    fn equalizer_packet() {
        let snapshot = Snapshot::parse(&body()).unwrap();
        let (next, packet) = snapshot.set_equalizer(2, &[40, 30, 10, 0, 0, 0, 0, -99]);
        assert_eq!(packet[5..7], [0x02, 0x81]);
        assert_eq!(
            packet[9..packet.len() - 1],
            [2, 0, 160, 150, 130, 120, 120, 120, 120, 60]
        );
        assert_eq!(state_of(&next).eq_preset_id, 2);
    }
}
