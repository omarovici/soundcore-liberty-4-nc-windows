import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Bus, Car, House, Plane, TrainFront, Trees } from "lucide-react";
import { atmosphereFor } from "./atmosphere";
import { Choice, CodecDialog, DevicePicker, ModeOptions, ModePicker, ModeToggles, Toggle, inertWhen } from "./components";
import {
  BUTTON_ACTIONS,
  CUSTOM_PRESET,
  DEFAULT_PRESET,
  EQ_BANDS,
  FLAT_BANDS,
  GESTURES,
  LDAC_QUALITIES,
  MODELS,
  SAMPLE_RATES,
  actionsFor,
  presetName,
  presetsFor,
} from "./data";
import type { CodecType, LdacQuality, SceneMode, TransportationMode, UpdateInfo } from "./types";
import type { Earbuds } from "./useEarbuds";
import { Waves } from "./Waves";

const TRAVEL: [TransportationMode, typeof Plane][] = [
  ["Plane", Plane],
  ["Train", TrainFront],
  ["Bus", Bus],
  ["Car", Car],
];

const SCENES: [SceneMode, typeof Plane][] = [
  ["Transport", TrainFront],
  ["Outdoor", Trees],
  ["Indoor", House],
];

const TUNED = { noise_canceling_mode: "Transportation" } as const;

export function NoisePage({ e }: { e: Earbuds }) {
  const m = e.earbuds.sound_modes;
  const can = MODELS[e.earbuds.model];
  const air = atmosphereFor(e.earbuds);
  const cancelling = m.ambient_sound_mode === "NoiseCanceling";
  const tuned = m.noise_canceling_mode === "Transportation";

  return (
    <main className="noise live" {...inertWhen(!e.earbuds.connected)}>
      <div className="say">
        <h1>{air.word}</h1>
        <p>{air.line}</p>
      </div>
      <Waves open={air.open} lines={9} width={980} height={260} />
      <div className="scale">
        <ModePicker e={e} />
        <ModeOptions e={e} />
      </div>
      <div className="extras">
        {!cancelling || !can.levels ? null : can.tunedFor === "scenes" ? (
          <div className="travel" role="group" aria-label="Noise cancelling for a place">
            <span>Tuned for</span>
            {SCENES.map(([place, Icon]) => (
              <Choice
                key={place}
                on={tuned && m.scene_mode === place}
                onClick={() => e.setSoundModes({ ...TUNED, scene_mode: place })}
              >
                <Icon size={20} strokeWidth={1.75} aria-hidden="true" />
                {place}
              </Choice>
            ))}
          </div>
        ) : (
          <div className="travel" role="group" aria-label="Travel presets">
            <span>Travelling by</span>
            {TRAVEL.map(([by, Icon]) => (
              <Choice
                key={by}
                on={tuned && m.transportation_mode === by}
                onClick={() => e.setSoundModes({ ...TUNED, transportation_mode: by })}
              >
                <Icon size={20} strokeWidth={1.75} aria-hidden="true" />
                {by}
              </Choice>
            ))}
          </div>
        )}
        <div className="toggles">
          <ModeToggles e={e} />
        </div>
      </div>
    </main>
  );
}

const decibels = (v: number) => `${v > 0 ? "+" : v < 0 ? "−" : ""}${Math.abs(v / 10).toFixed(1)}`;

/** Smooth line through the eight bands, on a 700 by 120 canvas. */
function eqCurve(bands: number[]) {
  const points = bands.map((b, i) => [((i + 0.5) / 8) * 700, 60 - b]);
  points.unshift([0, points[0][1]]);
  points.push([700, points[points.length - 1][1]]);
  return points.reduce((d, [x, y], i) => {
    if (i === 0) return `M${x},${y}`;
    const [px, py] = points[i - 1];
    const mid = (px + x) / 2;
    return `${d} C${mid},${py} ${mid},${y} ${x},${y}`;
  }, "");
}

export function SoundPage({ e }: { e: Earbuds }) {
  const [asking, setAsking] = useState<CodecType | null>(null);
  const { connected, eq_preset_id, surround_sound } = e.earbuds;
  const bands = EQ_BANDS.map((_, i) => e.earbuds.eq_bands[i] ?? 0);
  const curve = eqCurve(bands);
  const { driver } = e;
  const can = MODELS[e.earbuds.model];
  const codecs = driver.supported && can.ldac;

  const chooseCodec = (codec: CodecType) => {
    if (e.codecNeedsRestart(codec)) setAsking(codec);
    else void e.setCodec(codec);
  };

  return (
    <main className="page">
      <div className={codecs || can.surround ? "cols" : undefined}>
        <section className="live" {...inertWhen(!connected)}>
          <header>
            <h2>{presetName(eq_preset_id)}</h2>
            <button type="button" className="quiet" onClick={() => e.setEqualizer(DEFAULT_PRESET, FLAT_BANDS)}>
              Reset
            </button>
          </header>
          <div className="graph">
            <svg viewBox="0 0 700 120" preserveAspectRatio="none" aria-hidden="true">
              <path className="area" d={`${curve} L700,120 L0,120 Z`} />
              <path d={curve} />
            </svg>
            <div className="eq">
              {EQ_BANDS.map((name, i) => (
                <label className="band" key={name}>
                  <output>{decibels(bands[i])}</output>
                  <input
                    type="range"
                    min={-60}
                    max={60}
                    step={5}
                    value={bands[i]}
                    aria-label={`${name} hertz`}
                    aria-valuetext={`${decibels(bands[i])} decibels`}
                    onChange={(ev) =>
                      e.setEqualizer(CUSTOM_PRESET, bands.map((b, j) => (j === i ? Number(ev.target.value) : b)))
                    }
                  />
                  <span>{name}</span>
                </label>
              ))}
            </div>
          </div>
          <div className="presets" role="group" aria-label="Equalizer presets">
            {presetsFor(e.earbuds.model).map((p) => (
              <Choice key={p.id} on={eq_preset_id === p.id} onClick={() => e.setEqualizer(p.id, p.bands)}>
                {p.name}
              </Choice>
            ))}
          </div>
        </section>

        <section className="side">
          {codecs && (
            <>
              <div>
                <h2>{e.codecName}</h2>
                <p>
                  {driver.driver_installed
                    ? `${driver.bitrate_kbps} kbps, ${driver.sample_rate_hz / 1000} kHz / ${driver.bits_per_sample}-bit`
                    : "The LDAC driver is not installed, so Windows chooses how audio is sent."}
                </p>
              </div>
              <div className="choice" role="group" aria-label="Audio codec">
                {(["Ldac", "Aac", "Sbc"] as CodecType[]).map((c) => (
                  <Choice key={c} on={e.codec === c} onClick={() => chooseCodec(c)}>
                    {c.toUpperCase()}
                  </Choice>
                ))}
              </div>
              {e.codec === "Ldac" && (
                <div className="fields">
                  <label>
                    Bitrate
                    <select value={e.quality} onChange={(ev) => e.changeQuality(ev.target.value as LdacQuality)}>
                      {LDAC_QUALITIES.map((q) => (
                        <option key={q.id} value={q.id}>
                          {q.label}
                        </option>
                      ))}
                    </select>
                  </label>
                  <label>
                    Sample rate
                    <select value={e.sampleRate} onChange={(ev) => e.changeSampleRate(Number(ev.target.value))}>
                      {SAMPLE_RATES.map((r) => (
                        <option key={r} value={r}>
                          {r / 1000} kHz
                        </option>
                      ))}
                    </select>
                  </label>
                </div>
              )}
            </>
          )}
          {can.surround && (
            <div className="live" {...inertWhen(!connected)}>
              <Toggle wide on={surround_sound} onChange={e.setSurround}>
                3D surround sound
              </Toggle>
            </div>
          )}
        </section>
      </div>
      <CodecDialog e={e} next={asking} onClose={() => setAsking(null)} />
    </main>
  );
}

export function TouchPage({ e }: { e: Earbuds }) {
  const { model, buttons, touch_lock } = e.earbuds;
  return (
    <main className="page live" {...inertWhen(!e.earbuds.connected)}>
      <header>
        <h2>Touch controls</h2>
        <button type="button" className="quiet" onClick={() => void e.resetButtons()}>
          Reset to default
        </button>
      </header>
      <div className="cols even">
        {([0, 1] as const).map((side) => (
          <section key={side}>
            <h3>{side === 0 ? "Left earbud" : "Right earbud"}</h3>
            {GESTURES.map((g) => {
              const action = buttons[g.keys[side]];
              const actions = actionsFor(model, g.buttonId);
              const known = actions.some((a) => a.id === action);
              return (
                <label className="gesture" key={g.buttonId}>
                  <span className="taps" aria-hidden="true">
                    {g.taps ? Array.from({ length: g.taps }, (_, i) => <i key={i} />) : <i className="hold" />}
                  </span>
                  <span>{g.label}</span>
                  <select value={action} onChange={(ev) => e.setButton(side, g.buttonId, Number(ev.target.value))}>
                    {!known && (
                      <option value={action}>{BUTTON_ACTIONS.find((a) => a.id === action)?.label ?? "Other"}</option>
                    )}
                    {actions.map((a) => (
                      <option key={a.id} value={a.id}>
                        {a.label}
                      </option>
                    ))}
                  </select>
                </label>
              );
            })}
          </section>
        ))}
      </div>
      {MODELS[model].touchLock && (
        <Toggle on={touch_lock} onChange={e.setTouchLock}>
          Lock touch controls
        </Toggle>
      )}
    </main>
  );
}

export function SettingsPage({ e }: { e: Earbuds }) {
  const { settings: s, saveSettings, earbuds, driver } = e;
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [updateInfo, setUpdateInfo] = useState<UpdateInfo | null>(null);
  const [updateError, setUpdateError] = useState<string | null>(null);

  const handleCheckUpdates = async () => {
    setCheckingUpdate(true);
    setUpdateError(null);
    try {
      const info = await invoke<UpdateInfo>("check_for_updates");
      setUpdateInfo(info);
    } catch (err) {
      setUpdateError(String(err));
    } finally {
      setCheckingUpdate(false);
    }
  };

  const handleOpenUpdate = async (url: string) => {
    try {
      await invoke("open_release_url", { url });
    } catch (err) {
      setUpdateError(String(err));
    }
  };

  const { headphones, ldac } = MODELS[earbuds.model];
  const known = (value: string) => value && value !== "--" ? value : "Unknown";
  const details: [string, string][] = [
    ["Model", earbuds.device_name || "Unknown"],
    [
      "Firmware",
      headphones
        ? known(earbuds.firmware_left)
        : `Left ${known(earbuds.firmware_left)}, right ${known(earbuds.firmware_right)}`,
    ],
    ["Serial number", known(earbuds.serial_number)],
    ["Bluetooth address", known(earbuds.bt_address)],
  ];
  // Windows has the driver, the taskbar and the "open with" setting. macOS has a menu bar.
  const windows = driver.supported;
  if (windows && ldac) {
    details.push([
      "LDAC driver",
      driver.driver_installed
        ? `${driver.stream_state}. ${driver.packets_sent.toLocaleString()} packets sent, ${driver.packets_dropped.toLocaleString()} dropped`
        : "Not installed",
    ]);
  }

  return (
    <main className="page">
      <h2>Settings</h2>
      {e.devices.length > 1 && (
        <div className="option">
          <div>
            <h3>Device</h3>
            <p>Used again the next time several are connected</p>
          </div>
          <div className="pick">
            <DevicePicker e={e} label="Device" />
          </div>
        </div>
      )}
      <div className="option">
        <div>
          <h3>Show battery as</h3>
          <p>Used in this window and in the {windows ? "taskbar" : "menu bar"} panel</p>
        </div>
        <div className="choice" role="group" aria-label="Show battery as">
          <Choice on={s.battery_style === "Bars"} onClick={() => void saveSettings({ battery_style: "Bars" })}>
            Bars
          </Choice>
          <Choice on={s.battery_style === "Percent"} onClick={() => void saveSettings({ battery_style: "Percent" })}>
            Percentage
          </Choice>
        </div>
      </div>
      <div className="list">
        {windows && (
          <Toggle wide on={s.open_with_windows} onChange={(on) => void saveSettings({ open_with_windows: on })}>
            Open with Windows
          </Toggle>
        )}
        <Toggle wide on={s.start_minimized} onChange={(on) => void saveSettings({ start_minimized: on })}>
          Start in the {windows ? "system tray" : "menu bar"}
        </Toggle>
        <Toggle wide on={s.minimize_to_tray} onChange={(on) => void saveSettings({ minimize_to_tray: on })}>
          Keep running when closed
        </Toggle>
        <Toggle wide on={s.auto_connect} onChange={(on) => void saveSettings({ auto_connect: on })}>
          Connect automatically
        </Toggle>
      </div>
      <div className="option">
        <div>
          <h3>App updates</h3>
          <p>
            {updateError
              ? updateError
              : updateInfo
                ? updateInfo.update_available
                  ? `Version v${updateInfo.latest_version} is available (current: v${updateInfo.current_version})`
                  : `You are up to date (v${updateInfo.current_version})`
                : "Current version v0.2.1"}
          </p>
        </div>
        <div style={{ display: "flex", gap: 8 }}>
          {updateInfo?.update_available && (
            <button
              type="button"
              className="primary"
              onClick={() => void handleOpenUpdate(updateInfo.download_url ?? updateInfo.release_url)}
            >
              Download v{updateInfo.latest_version}
            </button>
          )}
          <button
            type="button"
            className="quiet"
            disabled={checkingUpdate}
            onClick={() => void handleCheckUpdates()}
          >
            {checkingUpdate ? "Checking..." : "Check for updates"}
          </button>
        </div>
      </div>
      <header>
        <h3>About your {headphones ? "headphones" : "earbuds"}</h3>
        {earbuds.connected && (
          <button type="button" className="quiet" onClick={() => void e.refresh()}>
            Refresh
          </button>
        )}
      </header>
      <dl className="details">
        {details.map(([name, value]) => (
          <div key={name}>
            <dt>{name}</dt>
            <dd>{value}</dd>
          </div>
        ))}
      </dl>
    </main>
  );
}
