import { useCallback, useEffect, useRef, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { CODEC_NAMES, CUSTOM_PRESET, DEFAULT_DRIVER, DEFAULT_EARBUDS, DEFAULT_SETTINGS } from "./data";
import type { AppSettings, CodecType, DriverStatus, EarbudState, LdacQuality, PairedDevice, SoundModes } from "./types";

const POLL_MS = 2500;
/** Returning to a window re-reads battery and modes from the earbuds, at most this often. */
const REFRESH_MS = 30_000;
/** Wait for the slider to settle before writing to the earbuds. */
const EQ_DELAY_MS = 180;

const DISCONNECTED = "Bluetooth disconnected. Put on your earbuds or headphones, then connect.";
const LOST_CONNECTION = ["0x800703E3", "0x80072745", "aborted", "closed", "not connected"];

/**
 * All state and commands for the earbuds, driver and app settings.
 * The main window and the tray panel each use it; both read the same Rust state.
 */
export function useEarbuds(isPanel: boolean) {
  const [earbuds, setEarbuds] = useState<EarbudState>(DEFAULT_EARBUDS);
  const [driver, setDriver] = useState<DriverStatus>(DEFAULT_DRIVER);
  const [devices, setDevices] = useState<PairedDevice[]>([]);
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [quality, setQuality] = useState<LdacQuality>("Hq990");
  const [sampleRate, setSampleRate] = useState(96000);
  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  // Polling must not overwrite a change that is still on its way to the earbuds.
  const inFlight = useRef(0);
  const latest = useRef(0);
  const eqTimer = useRef<number>();
  const eqWaiting = useRef(false);
  const lastRefresh = useRef(0);
  const wasConnected = useRef(false);
  const adoptedDriver = useRef(false);

  const accept = useCallback((next: EarbudState) => {
    if (wasConnected.current && !next.connected) setNotice((n) => n ?? DISCONNECTED);
    if (!wasConnected.current && next.connected) {
      setNotice(null);
      setError(null);
    }
    wasConnected.current = next.connected;
    setEarbuds(next);
  }, []);

  const fail = useCallback((e: unknown) => {
    const message = String(e);
    if (LOST_CONNECTION.some((part) => message.includes(part))) {
      wasConnected.current = false;
      setEarbuds((prev) => ({ ...prev, connected: false }));
      setNotice(DISCONNECTED);
      setError(null);
    } else {
      setError(message.charAt(0).toUpperCase() + message.slice(1));
    }
  }, []);

  const poll = useCallback(async () => {
    try {
      const status = await invoke<DriverStatus>("get_driver_status");
      setDriver(status);
      if (!adoptedDriver.current && status.driver_installed && status.active_codec === "Ldac") {
        setQuality(status.ldac_quality);
        setSampleRate(status.sample_rate_hz);
      }
      adoptedDriver.current = true;

      const before = latest.current;
      const next = await invoke<EarbudState>("check_connection");
      const settled = inFlight.current === 0 && !eqWaiting.current && before === latest.current;
      if (settled) accept(next);
    } catch {
      // The next poll tries again.
    }
  }, [accept]);

  /** Runs a command that answers with the new earbud state. Only the newest answer counts. */
  const run = useCallback(
    async (command: string, args?: Record<string, unknown>) => {
      const id = ++latest.current;
      inFlight.current++;
      setError(null);
      try {
        const next = await invoke<EarbudState>(command, args);
        if (id === latest.current) accept(next);
        return true;
      } catch (e) {
        fail(e);
        return false;
      } finally {
        inFlight.current--;
        // Nothing newer is waiting: show what the earbuds really have, also after an error.
        if (id === latest.current) void poll();
      }
    },
    [accept, fail, poll]
  );

  const loadDevices = useCallback(async () => {
    // Without a list there is nothing to choose from. Connecting reports what is wrong.
    setDevices(await invoke<PairedDevice[]>("list_devices").catch(() => []));
  }, []);

  const connect = useCallback(async (address?: string) => {
    setBusy(true);
    lastRefresh.current = Date.now();
    await run("connect_earbuds", { address });
    setBusy(false);
    void loadDevices();
  }, [loadDevices, run]);

  const refresh = useCallback(async () => {
    lastRefresh.current = Date.now();
    await run("refresh_earbud_state");
  }, [run]);

  const loadSettings = useCallback(async () => {
    const saved = await invoke<AppSettings>("get_app_settings");
    setSettings(saved);
    return saved;
  }, []);

  useEffect(() => {
    const start = async () => {
      try {
        const saved = await loadSettings();
        // Only one window connects on launch.
        if (isPanel || !saved.auto_connect) return;
        setBusy(true);
        lastRefresh.current = Date.now();
        accept(await invoke<EarbudState>("connect_earbuds"));
      } catch {
        // The earbuds are often still in their case at launch. The Connect button stays visible.
      } finally {
        setBusy(false);
      }
    };
    const onFocus = () => {
      void loadSettings().catch(() => undefined);
      void loadDevices();
      if (wasConnected.current && inFlight.current === 0 && Date.now() - lastRefresh.current > REFRESH_MS) {
        void refresh();
      } else {
        void poll();
      }
    };
    void start();
    void poll();
    window.addEventListener("focus", onFocus);
    // The panel is hidden whenever it loses focus, so it has nothing to update then.
    const timer = window.setInterval(() => {
      if (!isPanel || document.hasFocus()) void poll();
    }, POLL_MS);
    return () => {
      window.removeEventListener("focus", onFocus);
      window.clearInterval(timer);
    };
  }, [accept, isPanel, loadDevices, loadSettings, poll, refresh]);

  // The app follows the device in use, so the list changes with it.
  useEffect(() => void loadDevices(), [loadDevices, earbuds.bt_address, earbuds.connected]);

  // A message about something that worked goes away by itself.
  useEffect(() => {
    if (!notice || !earbuds.connected) return;
    const timer = window.setTimeout(() => setNotice(null), 5000);
    return () => window.clearTimeout(timer);
  }, [notice, earbuds.connected]);

  const patch = (change: Partial<EarbudState>) => setEarbuds((prev) => ({ ...prev, ...change }));

  const setSoundModes = (change: Partial<SoundModes>) => {
    const modes = { ...earbuds.sound_modes, ...change };
    patch({ sound_modes: modes });
    void run("set_sound_modes", { modes });
  };

  const setGameMode = (enabled: boolean) => {
    patch({ gaming_mode: enabled });
    void run("set_gaming_mode", { enabled });
  };

  const setSurround = (enabled: boolean) => {
    patch({ surround_sound: enabled });
    void run("set_surround_sound", { enabled });
  };

  const setTouchLock = (enabled: boolean) => {
    patch({ touch_lock: enabled });
    void run("set_touch_lock", { enabled });
  };

  const setEqualizer = (presetId: number, bands: number[]) => {
    patch({ eq_preset_id: presetId, eq_bands: bands });
    window.clearTimeout(eqTimer.current);
    latest.current++;
    const send = () => {
      eqWaiting.current = false;
      void run("set_equalizer", { presetId, bands });
    };
    if (presetId === CUSTOM_PRESET) {
      eqWaiting.current = true;
      eqTimer.current = window.setTimeout(send, EQ_DELAY_MS);
    } else {
      send();
    }
  };

  const setButton = (side: 0 | 1, buttonId: number, actionId: number) =>
    void run("set_button_action", { side, buttonId, actionId });

  const resetButtons = async () => {
    if (await run("reset_buttons")) setNotice("Touch controls are back to their defaults.");
  };

  /** LDAC lives in the earbud firmware; the other codecs only change the Windows driver. */
  const codecNeedsRestart = (codec: CodecType) =>
    earbuds.connected && (codec === "Ldac") !== earbuds.ldac_enabled;

  const setCodec = async (codec: CodecType, nextQuality = quality, nextRate = sampleRate) => {
    const ldac = codec === "Ldac";
    const sampleRateHz = ldac ? nextRate : 48000;
    setError(null);
    inFlight.current++;
    try {
      if (codecNeedsRestart(codec)) {
        latest.current++;
        const [state, status] = await invoke<[EarbudState, DriverStatus]>("set_ldac_mode", {
          enabled: ldac,
          quality: nextQuality,
          sampleRateHz,
        });
        setNotice(
          `The earbuds are restarting to ${ldac ? "use LDAC" : "leave LDAC"}. Connect again in a few seconds.`
        );
        accept(state);
        setDriver(status);
        // set_ldac_mode always leaves LDAC for AAC; only call driver if installed.
        if (codec !== "Sbc" || !status.driver_installed) return;
      }
      if (!driver.driver_installed) {
        if (codec === "Sbc") {
          setNotice("Install the Windows LDAC A2DP driver (l4nc_a2dp.sys) to force SBC.");
        }
        return;
      }
      setDriver(
        await invoke<DriverStatus>("set_driver_codec", {
          codec,
          quality: nextQuality,
          sampleRateHz,
          bitsPerSample: ldac ? 24 : 16,
        })
      );
    } catch (e) {
      fail(e);
    } finally {
      inFlight.current--;
    }
  };

  const codec: CodecType = earbuds.ldac_enabled ? "Ldac" : driver.active_codec;

  const changeQuality = (next: LdacQuality) => {
    setQuality(next);
    if (codec === "Ldac") void setCodec("Ldac", next, sampleRate);
  };

  const changeSampleRate = (next: number) => {
    setSampleRate(next);
    if (codec === "Ldac") void setCodec("Ldac", quality, next);
  };

  const saveSettings = async (change: Partial<AppSettings>) => {
    const previous = settings;
    const next = { ...settings, ...change };
    setSettings(next);
    try {
      setSettings(await invoke<AppSettings>("save_app_settings", { newSettings: next }));
    } catch (e) {
      setSettings(previous);
      setError(`The setting was not saved. ${String(e)}`);
    }
  };

  return {
    earbuds, driver, settings, quality, sampleRate, codec, busy, notice, error,
    codecName: CODEC_NAMES[codec],
    dismissError: () => setError(null),
    devices, connect, refresh, setSoundModes, setGameMode, setSurround, setTouchLock, setEqualizer,
    setButton, resetButtons, codecNeedsRestart, setCodec, changeQuality, changeSampleRate, saveSettings,
  };
}

export type Earbuds = ReturnType<typeof useEarbuds>;
