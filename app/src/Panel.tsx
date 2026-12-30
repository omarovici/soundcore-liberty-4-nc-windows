import { useEffect, useLayoutEffect, useRef } from "react";
import { invoke } from "@tauri-apps/api/core";
import { atmosphereFor } from "./atmosphere";
import { Banner, Battery, DevicePicker, ModeOptions, ModePicker, ModeToggles, inertWhen } from "./components";
import { CUSTOM_PRESET, MODELS, presetsFor } from "./data";
import type { Earbuds } from "./useEarbuds";
import { Waves } from "./Waves";

const call = (command: string, args?: Record<string, unknown>) => void invoke(command, args).catch(() => undefined);

/** Quick controls that open from the tray icon. The window follows the height of this content. */
export function Panel({ e }: { e: Earbuds }) {
  const root = useRef<HTMLDivElement>(null);
  const { connected, model, eq_preset_id } = e.earbuds;
  const presets = presetsFor(model);
  const codec = e.driver.supported && MODELS[model].ldac;
  const air = atmosphereFor(e.earbuds);

  useLayoutEffect(() => {
    const el = root.current;
    if (!el) return;
    const observer = new ResizeObserver(() => call("resize_panel", { height: Math.ceil(el.getBoundingClientRect().height) }));
    observer.observe(el);
    return () => observer.disconnect();
  }, []);

  useEffect(() => {
    const onKey = (ev: KeyboardEvent) => ev.key === "Escape" && call("hide_panel");
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  return (
    <div className="panel" ref={root}>
      <div className="say">
        <h1>{connected ? air.word : "Not connected"}</h1>
        {connected && <p>{air.line}</p>}
      </div>
      {connected && <Waves open={air.open} lines={4} width={372} height={84} />}
      <Battery e={e} />
      <Banner e={e} />
      <div className="controls live" {...inertWhen(!connected)}>
        <ModePicker e={e} />
        <ModeOptions e={e} />
        <div className="pairs">
          <ModeToggles e={e} />
        </div>
        <label className="preset">
          Equalizer
          <select
            value={presets.some((p) => p.id === eq_preset_id) ? eq_preset_id : CUSTOM_PRESET}
            onChange={(ev) => {
              const preset = presets.find((p) => p.id === Number(ev.target.value));
              if (preset) e.setEqualizer(preset.id, preset.bands);
            }}
          >
            {presets.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
            <option value={CUSTOM_PRESET} hidden>
              Custom
            </option>
          </select>
        </label>
      </div>
      <footer>
        {e.devices.length > 1 ? (
          <DevicePicker e={e} label="Device" />
        ) : (
          <p>{connected ? (codec ? `Connected, ${e.codecName}` : "Connected") : e.busy ? "Connecting…" : "Disconnected"}</p>
        )}
        <button type="button" onClick={() => call("open_main_window")}>
          Open full app
        </button>
      </footer>
    </div>
  );
}
