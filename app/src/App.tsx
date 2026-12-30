import { useLayoutEffect, useState } from "react";
import { atmosphereFor } from "./atmosphere";
import { Banner, Battery } from "./components";
import { NoisePage, SettingsPage, SoundPage, TouchPage } from "./pages";
import { MODELS } from "./data";
import { Panel } from "./Panel";
import { useEarbuds } from "./useEarbuds";

const TABS = [
  ["noise", "Noise", NoisePage],
  ["sound", "Sound", SoundPage],
  ["touch", "Touch", TouchPage],
  ["settings", "Settings", SettingsPage],
] as const;

export default function App({ isPanel }: { isPanel: boolean }) {
  const e = useEarbuds(isPanel);
  const [tab, setTab] = useState<(typeof TABS)[number][0]>("noise");
  const { sky, ink } = atmosphereFor(e.earbuds);

  // The whole window takes the colour of what you hear.
  useLayoutEffect(() => {
    const style = document.documentElement.style;
    style.setProperty("--sky", sky);
    style.setProperty("--ink", ink);
  }, [sky, ink]);

  if (isPanel) return <Panel e={e} />;

  // Another device may not have the open section.
  const tabs = TABS.filter(([id]) => id !== "touch" || MODELS[e.earbuds.model].touch);
  const [current, , Page] = tabs.find(([id]) => id === tab) ?? tabs[0];
  return (
    <div className="app">
      <header className="top">
        <nav aria-label="Sections">
          {tabs.map(([id, name]) => (
            <button key={id} type="button" aria-current={current === id ? "page" : undefined} onClick={() => setTab(id)}>
              {name}
            </button>
          ))}
        </nav>
        <Battery e={e} />
      </header>
      <Banner e={e} />
      <Page e={e} />
    </div>
  );
}
