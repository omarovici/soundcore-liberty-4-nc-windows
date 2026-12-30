import { useEffect, useRef, type ReactNode } from "react";
import { Zap } from "lucide-react";
import { CODEC_NAMES, MODELS } from "./data";
import type { AmbientSoundMode, CodecType, SceneMode } from "./types";
import type { Earbuds } from "./useEarbuds";

/** Spread onto a container to take it out of use while the earbuds are away. (React 18 has no `inert` prop.) */
export const inertWhen = (off: boolean) => (off ? { inert: "" } : {}) as Record<string, string>;

export function Choice({ on, wide, label, onClick, children }: {
  on: boolean;
  wide?: boolean;
  label?: string;
  onClick: () => void;
  children: ReactNode;
}) {
  return (
    <button type="button" className={wide ? "w" : undefined} aria-pressed={on} aria-label={label} onClick={onClick}>
      {children}
    </button>
  );
}

export function Toggle({ on, onChange, wide, children }: {
  on: boolean;
  onChange: (next: boolean) => void;
  wide?: boolean;
  children: ReactNode;
}) {
  return (
    <button type="button" role="switch" aria-checked={on} className={wide ? "tog wide" : "tog"} onClick={() => onChange(!on)}>
      {children}
    </button>
  );
}

/** Left, right and case (or one battery), as bars or as a percentage. Clicking switches between the two. */
export function Battery({ e }: { e: Earbuds }) {
  const { connected, model, battery_steps, battery_left, battery_right, battery_case, charging_left, charging_right } = e.earbuds;
  const bars = e.settings.battery_style === "Bars";
  const cells: [string, number, boolean][] = MODELS[model].headphones
    ? [["Battery", battery_left, charging_left]]
    : [
        ["Left", battery_left, charging_left],
        ["Right", battery_right, charging_right],
        ["Case", battery_case, false],
      ];
  const share = (level: number) => Math.min(1, level / battery_steps);
  const percent = (level: number) => `${Math.round(share(level) * 100)}%`;
  const spoken = cells
    .map(([name, level, charging]) => `${name} ${percent(level)}${charging ? ", charging" : ""}`)
    .join(". ");

  return (
    <button
      type="button"
      className="battery"
      title={bars ? "Show battery as a percentage" : "Show battery as bars"}
      aria-label={`${cells.length > 1 ? "Battery. " : ""}${connected ? spoken : "Not connected"}. Show as ${bars ? "percentage" : "bars"}.`}
      onClick={() => void e.saveSettings({ battery_style: bars ? "Percent" : "Bars" })}
    >
      {cells.map(([name, level, charging]) => (
        <span className="cell" key={name}>
          <span>{name}</span>
          {connected && charging && <Zap className="bolt" size={14} fill="currentColor" />}
          {bars ? (
            <b className="bars">
              {[1, 2, 3, 4, 5].map((n) => (
                <i key={n} className={connected && n <= Math.ceil(share(level) * 5) ? "on" : undefined} />
              ))}
            </b>
          ) : (
            <b className="num">{connected ? percent(level) : "–"}</b>
          )}
        </span>
      ))}
    </button>
  );
}

/** Connection state, errors and confirmations share one place. */
export function Banner({ e }: { e: Earbuds }) {
  if (e.error) {
    return (
      <div className="banner" role="alert">
        <p>{e.error}</p>
        <button type="button" onClick={e.earbuds.connected ? e.dismissError : () => void e.connect()} disabled={e.busy}>
          {e.earbuds.connected ? "Dismiss" : e.busy ? "Connecting…" : "Try again"}
        </button>
      </div>
    );
  }
  if (!e.earbuds.connected) {
    return (
      <div className="banner" role="status">
        <p>{e.busy ? "Looking for your earbuds or headphones…" : e.notice ?? "Put on your earbuds or headphones, then connect."}</p>
        <button type="button" onClick={() => void e.connect()} disabled={e.busy}>
          {e.busy ? "Connecting…" : "Connect"}
        </button>
      </div>
    );
  }
  return e.notice ? (
    <div className="banner" role="status">
      <p>{e.notice}</p>
    </div>
  ) : null;
}

const MODES: [AmbientSoundMode, string][] = [
  ["NoiseCanceling", "Noise cancellation"],
  ["Normal", "Normal"],
  ["Transparency", "Transparency"],
];

const SCENES: SceneMode[] = ["Transport", "Outdoor", "Indoor"];

/** Only useful with more than one supported device, so it hides otherwise. */
export function DevicePicker({ e, label }: { e: Earbuds; label: string }) {
  if (e.devices.length < 2) return null;
  const { bt_address } = e.earbuds;
  return (
    <select
      aria-label={label}
      value={bt_address}
      disabled={e.busy}
      onChange={(ev) => void e.connect(ev.target.value)}
    >
      <option value="" hidden>
        {e.busy ? "Connecting…" : "Choose a device"}
      </option>
      {e.devices.map((d) => (
        <option key={d.address} value={d.address}>
          {d.name.replace(/^soundcore /i, "")}
          {d.connected ? "" : " (not connected)"}
        </option>
      ))}
    </select>
  );
}

/** The three modes of the earbuds. Each one keeps its own options, so switching brings them back. */
export function ModePicker({ e }: { e: Earbuds }) {
  const mode = e.earbuds.sound_modes.ambient_sound_mode;
  return (
    <div className="zone modes" role="group" aria-label="Mode">
      <div>
        {MODES.map(([id, name]) => (
          <Choice key={id} on={mode === id} onClick={() => e.setSoundModes({ ambient_sound_mode: id })}>
            {name}
          </Choice>
        ))}
      </div>
    </div>
  );
}

/** What the chosen mode offers on this model. Normal never has options. */
export function ModeOptions({ e }: { e: Earbuds }) {
  const m = e.earbuds.sound_modes;
  const can = MODELS[e.earbuds.model];
  if (m.ambient_sound_mode === "Normal") return null;
  if (m.ambient_sound_mode === "Transparency") {
    if (!can.voices) return null;
    return (
      <div className="zone" role="group" aria-label="What to let in">
        <div>
          <Choice on={m.transparency_mode === "FullyTransparent"} onClick={() => e.setSoundModes({ transparency_mode: "FullyTransparent" })}>
            Everything
          </Choice>
          <Choice on={m.transparency_mode === "VocalMode"} onClick={() => e.setSoundModes({ transparency_mode: "VocalMode" })}>
            Voices
          </Choice>
        </div>
      </div>
    );
  }
  if (!can.levels) {
    return (
      <div className="zone" role="group" aria-label="Noise cancelling for a place">
        <div>
          {SCENES.map((place) => (
            <Choice key={place} on={m.scene_mode === place} onClick={() => e.setSoundModes({ scene_mode: place })}>
              {place}
            </Choice>
          ))}
        </div>
      </div>
    );
  }
  return (
    <div className="zone" role="group" aria-label="Strength">
      <div>
        {[1, 2, 3, 4, 5].map((level) => (
          <Choice
            key={level}
            label={`Level ${level}`}
            on={m.noise_canceling_mode === "Manual" && m.manual_nc_level === level}
            onClick={() => e.setSoundModes({ noise_canceling_mode: "Manual", manual_nc_level: level })}
          >
            {level}
          </Choice>
        ))}
        <Choice wide on={m.noise_canceling_mode === "Adaptive"} onClick={() => e.setSoundModes({ noise_canceling_mode: "Adaptive" })}>
          Adaptive
        </Choice>
      </div>
    </div>
  );
}

/** On and off settings that go with the chosen mode. */
export function ModeToggles({ e }: { e: Earbuds }) {
  const m = e.earbuds.sound_modes;
  const can = MODELS[e.earbuds.model];
  return (
    <>
      {can.realTimeAdaptive && m.ambient_sound_mode === "NoiseCanceling" && (
        <Toggle on={m.real_time_adaptive} onChange={(on) => e.setSoundModes({ real_time_adaptive: on })}>
          Real-time adaptive
        </Toggle>
      )}
      {can.wind && m.ambient_sound_mode !== "Normal" && (
        <Toggle on={m.wind_noise_reduction} onChange={(on) => e.setSoundModes({ wind_noise_reduction: on })}>
          Reduce wind
        </Toggle>
      )}
      {can.gameMode && (
        <Toggle on={e.earbuds.gaming_mode} onChange={e.setGameMode}>
          Game mode
        </Toggle>
      )}
    </>
  );
}

/** Switching LDAC restarts the earbuds, so ask first instead of cutting the music without warning. */
export function CodecDialog({ e, next, onClose }: { e: Earbuds; next: CodecType | null; onClose: () => void }) {
  const ref = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    if (next) ref.current?.showModal();
    else ref.current?.close();
  }, [next]);

  const name = next ? CODEC_NAMES[next] : "";
  return (
    <dialog ref={ref} className="dialog" onClose={onClose} aria-labelledby="codec-title">
      <h2 id="codec-title">Switch to {name}?</h2>
      <p>
        {next === "Ldac"
          ? "Your earbuds will restart Bluetooth. Connecting to two devices at once turns off while LDAC is on."
          : "Your earbuds will restart Bluetooth. Connecting to two devices at once becomes available again."}
      </p>
      <div className="dialog-actions">
        <button type="button" onClick={onClose}>
          Keep {e.codecName}
        </button>
        <button
          type="button"
          className="primary"
          onClick={() => {
            if (next) void e.setCodec(next);
            onClose();
          }}
        >
          Switch to {name}
        </button>
      </div>
    </dialog>
  );
}
