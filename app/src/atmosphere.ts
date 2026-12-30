import { MODELS } from "./data";
import type { EarbudState } from "./types";

/** What the window looks and reads like for one noise mode. */
export interface Atmosphere {
  word: string;
  line: string;
  /** Window colour and the text colour on it. Every pair has at least 4.5:1 contrast. */
  sky: string;
  ink: string;
  /** How much of the outside world gets through, 0 to 1. Drives the wave height. */
  open: number;
}

const LEVELS: Atmosphere[] = [
  { word: "Level 1", line: "Takes the edge off and keeps you aware.", sky: "#aac2ee", ink: "#0b1a3c", open: 0.38 },
  { word: "Level 2", line: "Takes the edge off and keeps you aware.", sky: "#86a5e6", ink: "#081433", open: 0.27 },
  { word: "Level 3", line: "Most of the room fades away.", sky: "#3d5cba", ink: "#ffffff", open: 0.17 },
  { word: "Level 4", line: "Most of the room fades away.", sky: "#2b3f96", ink: "#ffffff", open: 0.09 },
  { word: "Level 5", line: "As quiet as the earbuds can make it.", sky: "#1b2768", ink: "#ffffff", open: 0.02 },
];

const SCENES = {
  Transport: "Tuned for the rumble of traffic and travel.",
  Outdoor: "Tuned for streets and wind.",
  Indoor: "Tuned for voices and rooms.",
};

export function atmosphereFor({ model, sound_modes: m }: Pick<EarbudState, "model" | "sound_modes">): Atmosphere {
  if (m.ambient_sound_mode === "Normal") {
    return { word: "Normal", line: "No processing. The battery lasts longest here.", sky: "#dde2e5", ink: "#1c2429", open: 0.5 };
  }
  if (m.ambient_sound_mode === "Transparency") {
    return m.transparency_mode === "VocalMode"
      ? { word: "Voices", line: "Speech comes forward, the rest stays soft.", sky: "#ffd9b0", ink: "#3b1d08", open: 0.7 }
      : { word: MODELS[model].voices ? "Everything" : "Transparency", line: "You hear the whole room clearly.", sky: "#cfe8f5", ink: "#0b2a3c", open: 1 };
  }
  if (m.noise_canceling_mode === "Manual") {
    return LEVELS[Math.min(5, Math.max(1, m.manual_nc_level)) - 1];
  }
  if (m.noise_canceling_mode === "Transportation" || !MODELS[model].levels) {
    const tuned = { sky: "#4a2f7a", ink: "#ffffff", open: 0.05 };
    if (MODELS[model].tunedFor === "scenes") return { word: m.scene_mode, line: SCENES[m.scene_mode], ...tuned };
    const by = m.transportation_mode;
    return { word: by, line: `Tuned for the rumble of a ${by.toLowerCase()}.`, ...tuned };
  }
  return { word: "Adaptive", line: "Follows the noise and adjusts by itself.", sky: "#0d5259", ink: "#ecfffc", open: 0.06 };
}
