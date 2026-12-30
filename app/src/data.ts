import type {
  AppSettings,
  ButtonMappings,
  CodecType,
  DriverStatus,
  EarbudState,
  LdacQuality,
  Model,
} from "./types";

export const EQ_BANDS = ["100", "200", "400", "800", "1.6k", "3.2k", "6.4k", "12.8k"];
export const FLAT_BANDS = [0, 0, 0, 0, 0, 0, 0, 0];
export const DEFAULT_PRESET = 0x0000;
export const CUSTOM_PRESET = 0xfefe;

export const EQ_PRESETS: { id: number; name: string; bands: number[] }[] = [
  { id: 0x0000, name: "Anker Signature", bands: [0, 0, 0, 0, 0, 0, 0, 0] },
  { id: 0x0002, name: "Bass Booster", bands: [40, 30, 10, 0, 0, 0, 0, 0] },
  { id: 0x0003, name: "Bass Reducer", bands: [-40, -30, -10, 0, 0, 0, 0, 0] },
  { id: 0x0001, name: "Acoustic", bands: [30, 10, 20, 20, 40, 40, 30, 20] },
  { id: 0x0008, name: "Electronic", bands: [30, 20, -20, 20, 10, 20, 30, 30] },
  { id: 0x000a, name: "Hip-Hop", bands: [20, 30, -10, -10, 20, -10, 20, 30] },
  { id: 0x000f, name: "Pop", bands: [-10, 10, 20, 20, 10, -10, -20, -30] },
  { id: 0x0011, name: "Rock", bands: [30, 20, -10, -10, 10, 30, 30, 30] },
  { id: 0x0005, name: "Podcast", bands: [-30, 20, 40, 40, 30, 20, 0, -20] },
  { id: 0x0004, name: "Classical", bands: [30, 30, -20, -20, 0, 20, 30, 40] },
  { id: 0x0009, name: "Flat", bands: [-20, -20, -10, 0, 0, 0, -20, -20] },
  { id: 0x0014, name: "Treble Booster", bands: [-20, -20, -20, -10, 10, 20, 20, 40] },
];

/** A few presets are tuned differently on other models. */
const PRESET_TWEAKS: Partial<Record<Model, Record<number, number[]>>> = {
  R60iNc: {
    0x0001: [40, 10, 20, 20, 40, 40, 40, 20],
    0x000f: [-10, 10, 30, 30, 10, -10, -20, -30],
    0x0011: [30, 20, -10, -10, 10, 30, 40, 50],
  },
  LifeQ30: {
    0x0001: [40, 10, 20, 20, 40, 40, 40, 20],
    0x000f: [-10, 10, 30, 30, 10, -10, -20, -30],
  },
};

export const presetsFor = (model: Model) =>
  EQ_PRESETS.map((p) => ({ ...p, bands: PRESET_TWEAKS[model]?.[p.id] ?? p.bands }));

export const presetName = (id: number) =>
  EQ_PRESETS.find((p) => p.id === id)?.name ?? "Custom";

export const BUTTON_ACTIONS: { id: number; label: string }[] = [
  { id: 0, label: "Volume up" },
  { id: 1, label: "Volume down" },
  { id: 2, label: "Previous track" },
  { id: 3, label: "Next track" },
  { id: 4, label: "Ambient sound" },
  { id: 5, label: "Voice assistant" },
  { id: 6, label: "Play / pause" },
  { id: 9, label: "Game mode" },
  { id: 0xff, label: "Nothing" },
];

/** What each model can do. The interface asks here and shows nothing a model does not have. */
export interface Abilities {
  /** One battery and no left, right or case. */
  headphones: boolean;
  /** Noise cancelling in levels 1 to 5, and Adaptive. */
  levels: boolean;
  /** Noise cancelling tuned for something: a way to travel, or a kind of place. */
  tunedFor: "travel" | "scenes";
  realTimeAdaptive: boolean;
  /** Transparency for voices only, besides everything. */
  voices: boolean;
  wind: boolean;
  gameMode: boolean;
  surround: boolean;
  touch: boolean;
  touchLock: boolean;
  ldac: boolean;
}

export const MODELS: Record<Model, Abilities> = {
  Liberty4Nc: {
    headphones: false, levels: true, tunedFor: "travel", realTimeAdaptive: false, voices: true, wind: true,
    gameMode: true, surround: true, touch: true, touchLock: true, ldac: true,
  },
  R60iNc: {
    headphones: false, levels: true, tunedFor: "scenes", realTimeAdaptive: true, voices: true, wind: true,
    gameMode: false, surround: true, touch: true, touchLock: false, ldac: true,
  },
  LifeQ30: {
    headphones: true, levels: false, tunedFor: "scenes", realTimeAdaptive: false, voices: false, wind: false,
    gameMode: false, surround: false, touch: false, touchLock: false, ldac: false,
  },
};

/** On the R60i NC, a single press can only do what the soundcore app also offers for it. */
const R60I_SINGLE_PRESS = [0, 1, 2, 3, 6, 0xff];

export const actionsFor = (model: Model, buttonId: number) =>
  BUTTON_ACTIONS.filter((a) => {
    if (a.id === 9 && !MODELS[model].gameMode) return false;
    return model !== "R60iNc" || buttonId !== 2 || R60I_SINGLE_PRESS.includes(a.id);
  });

/** `taps: 0` means press and hold. `buttonId` is the id the firmware expects. */
export const GESTURES: {
  buttonId: number;
  label: string;
  taps: number;
  keys: [keyof ButtonMappings, keyof ButtonMappings];
}[] = [
  { buttonId: 2, label: "Single press", taps: 1, keys: ["left_single", "right_single"] },
  { buttonId: 0, label: "Double press", taps: 2, keys: ["left_double", "right_double"] },
  { buttonId: 5, label: "Triple press", taps: 3, keys: ["left_triple", "right_triple"] },
  { buttonId: 1, label: "Hold for 2 seconds", taps: 0, keys: ["left_long", "right_long"] },
];

export const CODEC_NAMES: Record<CodecType, string> = {
  None: "No codec",
  Sbc: "SBC",
  Aac: "AAC",
  Ldac: "LDAC",
};

export const LDAC_QUALITIES: { id: LdacQuality; label: string }[] = [
  { id: "Hq990", label: "990 kbps, best quality" },
  { id: "Sq660", label: "660 kbps, balanced" },
  { id: "Mq330", label: "330 kbps, most stable" },
  { id: "Abr", label: "Adaptive" },
];

export const SAMPLE_RATES = [96000, 48000, 44100];

export const DEFAULT_SETTINGS: AppSettings = {
  open_with_windows: false,
  start_minimized: false,
  minimize_to_tray: true,
  auto_connect: true,
  battery_style: "Bars",
};

export const DEFAULT_EARBUDS: EarbudState = {
  model: "Liberty4Nc",
  connected: false,
  device_name: "",
  bt_address: "",
  firmware_left: "",
  firmware_right: "",
  serial_number: "",
  battery_steps: 5,
  battery_left: 0,
  battery_right: 0,
  battery_case: 0,
  charging_left: false,
  charging_right: false,
  sound_modes: {
    ambient_sound_mode: "NoiseCanceling",
    noise_canceling_mode: "Adaptive",
    manual_nc_level: 5,
    adaptive_nc_level: 5,
    transparency_mode: "FullyTransparent",
    wind_noise_reduction: false,
    environment_detection: true,
    transportation_mode: "Plane",
    real_time_adaptive: false,
    scene_mode: "Transport",
  },
  gaming_mode: false,
  ldac_enabled: false,
  surround_sound: false,
  sound_leak_compensation: false,
  auto_play_pause: false,
  touch_lock: false,
  dual_connections: false,
  eq_preset_id: DEFAULT_PRESET,
  eq_bands: FLAT_BANDS,
  buttons: {
    left_single: 0,
    right_single: 1,
    left_double: 6,
    right_double: 3,
    left_triple: 2,
    right_triple: 5,
    left_long: 4,
    right_long: 4,
  },
};

export const DEFAULT_DRIVER: DriverStatus = {
  supported: true,
  driver_installed: false,
  stream_state: "",
  active_codec: "Aac",
  ldac_quality: "Hq990",
  sample_rate_hz: 48000,
  bits_per_sample: 16,
  bitrate_kbps: 256,
  packets_sent: 0,
  packets_dropped: 0,
};
