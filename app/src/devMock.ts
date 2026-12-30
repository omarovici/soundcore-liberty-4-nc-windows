// Development only: simulated earbuds for `npm run dev` in a browser. Never part of a build.
//   http://localhost:1420/            main window
//   http://localhost:1420/?panel      tray panel
//   add &r60i or &q30 for those models, &two for a second device, &mac for what macOS shows, or &away, &nodriver or &fail for those states
import { mockIPC, mockWindows } from "@tauri-apps/api/mocks";
import { DEFAULT_DRIVER, DEFAULT_EARBUDS, DEFAULT_SETTINGS } from "./data";
import type { ButtonMappings, DriverStatus, EarbudState } from "./types";

const BITRATE = { Hq990: 990, Sq660: 660, Mq330: 330, Abr: 660 };

export function installMock() {
  const query = new URLSearchParams(location.search);
  mockWindows(query.has("panel") ? "panel" : "main", "main", "panel");

  let settings = { ...DEFAULT_SETTINGS };
  let earbuds: EarbudState = {
    ...DEFAULT_EARBUDS,
    connected: query.has("panel") && !query.has("away"),
    bt_address: "00:00:00:00:00:00",
    firmware_left: "03.21",
    firmware_right: "03.21",
    serial_number: "SAMPLE",
    device_name: "soundcore Liberty 4 NC",
    battery_left: 4,
    battery_right: 5,
    battery_case: 3,
    charging_right: true,
    ldac_enabled: true,
    ...(query.has("r60i") && {
      model: "R60iNc" as const,
      device_name: "soundcore R60i NC",
      battery_steps: 10,
      battery_left: 7,
      battery_right: 9,
      battery_case: 3,
    }),
  };
  if (query.has("q30")) {
    earbuds = {
      ...earbuds,
      model: "LifeQ30",
      device_name: "Soundcore Life Q30",
      firmware_right: "",
      charging_right: false,
      sound_modes: { ...earbuds.sound_modes, noise_canceling_mode: "Transportation" },
    };
  }
  const devices = [
    { address: earbuds.bt_address, name: earbuds.device_name, model: earbuds.model, connected: true },
    ...(query.has("two") ? [{ address: "00:00:00:00:00:01", name: "soundcore Second", model: "R60iNc", connected: false }] : []),
  ];
  let driver: DriverStatus = query.has("mac")
    ? { ...DEFAULT_DRIVER, supported: false }
    : query.has("nodriver")
    ? DEFAULT_DRIVER
    : { ...DEFAULT_DRIVER, driver_installed: true, stream_state: "Streaming", active_codec: "Ldac", sample_rate_hz: 96000, bits_per_sample: 24, bitrate_kbps: 990, packets_sent: 48210 };

  const log: string[] = [];
  Object.assign(window, { mockLog: log });
  const wait = (ms: number) => new Promise((done) => setTimeout(done, ms));
  const update = (change: Partial<EarbudState>) => {
    if (!earbuds.connected) throw "not connected to earbuds";
    if (query.has("fail")) throw "RFCOMM I/O error: simulated";
    earbuds = { ...earbuds, ...change };
    return earbuds;
  };
  const setDriver = (a: any, codec: DriverStatus["active_codec"]) => {
    if (!driver.driver_installed) throw "l4nc_a2dp.sys kernel driver is not installed or not running";
    driver = { ...driver, active_codec: codec, ldac_quality: a.quality, sample_rate_hz: a.sampleRateHz, bits_per_sample: codec === "Ldac" ? 24 : 16, bitrate_kbps: codec === "Ldac" ? BITRATE[a.quality as keyof typeof BITRATE] : codec === "Aac" ? 256 : 328 };
    return driver;
  };

  mockIPC(async (command, payload) => {
    const a = payload as any;
    log.push(command);
    await wait(command === "connect_earbuds" ? 700 : 60);
    switch (command) {
      case "get_app_settings":
        return settings;
      case "save_app_settings":
        return (settings = a.newSettings);
      case "get_driver_status":
        return driver;
      case "check_connection":
        return earbuds;
      case "list_devices":
        return devices;
      case "connect_earbuds":
        if (query.has("away")) throw "no supported soundcore earbuds or headphones are paired with this computer";
        return (earbuds = { ...earbuds, connected: true });
      case "refresh_earbud_state":
        return update({});
      case "set_sound_modes":
        return update({ sound_modes: a.modes });
      case "set_gaming_mode":
        return update({ gaming_mode: a.enabled });
      case "set_surround_sound":
        return update({ surround_sound: a.enabled });
      case "set_touch_lock":
        return update({ touch_lock: a.enabled });
      case "set_equalizer":
        return update({ eq_preset_id: a.presetId, eq_bands: a.bands });
      case "set_button_action": {
        const gesture = ({ 2: "single", 0: "double", 5: "triple", 1: "long" } as Record<number, string>)[a.buttonId];
        const key = `${a.side ? "right" : "left"}_${gesture}` as keyof ButtonMappings;
        return update({ buttons: { ...earbuds.buttons, [key]: a.actionId } });
      }
      case "reset_buttons":
        return update({ buttons: DEFAULT_EARBUDS.buttons });
      case "set_driver_codec":
        return setDriver(a, a.codec);
      case "set_ldac_mode":
        update({ ldac_enabled: a.enabled });
        earbuds = { ...earbuds, connected: false };
        if (driver.driver_installed) setDriver(a, a.enabled ? "Ldac" : "Aac");
        return [earbuds, driver];
      default:
        console.info("[mock]", command, a);
        return null;
    }
  });
}
