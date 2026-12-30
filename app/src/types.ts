// Mirrors the Rust types in src-tauri/src/{protocol,driver_ipc,settings}.rs

export type Model = "Liberty4Nc" | "R60iNc" | "LifeQ30";
export type AmbientSoundMode = "NoiseCanceling" | "Transparency" | "Normal";
export type NoiseCancelingMode = "Manual" | "Adaptive" | "Transportation";
export type TransparencyMode = "FullyTransparent" | "VocalMode";
export type TransportationMode = "Plane" | "Train" | "Bus" | "Car";
/** The R60i NC and Life Q30 have these instead of travel modes. */
export type SceneMode = "Transport" | "Outdoor" | "Indoor";
export type CodecType = "None" | "Sbc" | "Aac" | "Ldac";
export type LdacQuality = "Hq990" | "Sq660" | "Mq330" | "Abr";
export type BatteryStyle = "Bars" | "Percent";

export interface PairedDevice {
  address: string;
  name: string;
  model: Model;
  connected: boolean;
}

export interface AppSettings {
  open_with_windows: boolean;
  start_minimized: boolean;
  minimize_to_tray: boolean;
  auto_connect: boolean;
  battery_style: BatteryStyle;
}

export interface SoundModes {
  ambient_sound_mode: AmbientSoundMode;
  noise_canceling_mode: NoiseCancelingMode;
  manual_nc_level: number;
  adaptive_nc_level: number;
  transparency_mode: TransparencyMode;
  wind_noise_reduction: boolean;
  environment_detection: boolean;
  transportation_mode: TransportationMode;
  scene_mode: SceneMode;
  /** R60i NC only: keeps adjusting the chosen strength to the noise around you. */
  real_time_adaptive: boolean;
}

export interface ButtonMappings {
  left_single: number;
  right_single: number;
  left_double: number;
  right_double: number;
  left_triple: number;
  right_triple: number;
  left_long: number;
  right_long: number;
}

export interface EarbudState {
  model: Model;
  connected: boolean;
  device_name: string;
  bt_address: string;
  firmware_left: string;
  firmware_right: string;
  serial_number: string;
  /** Battery levels run from 0 to this number. */
  battery_steps: number;
  battery_left: number;
  battery_right: number;
  battery_case: number;
  charging_left: boolean;
  charging_right: boolean;
  sound_modes: SoundModes;
  gaming_mode: boolean;
  ldac_enabled: boolean;
  surround_sound: boolean;
  sound_leak_compensation: boolean;
  auto_play_pause: boolean;
  touch_lock: boolean;
  dual_connections: boolean;
  eq_preset_id: number;
  eq_bands: number[];
  buttons: ButtonMappings;
}

export interface DriverStatus {
  /** False on macOS, where there is no LDAC driver. */
  supported: boolean;
  driver_installed: boolean;
  stream_state: string;
  active_codec: CodecType;
  ldac_quality: LdacQuality;
  sample_rate_hz: number;
  bits_per_sample: number;
  bitrate_kbps: number;
  packets_sent: number;
  packets_dropped: number;
}

export interface UpdateInfo {
  current_version: string;
  latest_version: string;
  update_available: boolean;
  release_url: string;
  download_url: string | null;
  release_notes: string;
}
