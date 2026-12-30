import { useEffect, useRef } from "react";

const STEPS = 120;
const FRAME_MS = 1000 / 30;

/**
 * Outside noise enters on the left; what is left of it after the earbuds leaves on the right.
 * `open` is how much gets through. It stands still when the window is in the background or the
 * system asks for reduced motion, so it costs nothing while you are doing something else.
 */
export function Waves({ open, lines, width, height }: {
  open: number;
  lines: number;
  width: number;
  height: number;
}) {
  const svg = useRef<SVGSVGElement>(null);
  const level = useRef(open);

  useEffect(() => {
    const paths = Array.from(svg.current?.children ?? []);
    const gap = height / lines;
    const still = window.matchMedia("(prefers-reduced-motion: reduce)");
    let frame = 0;
    let last = 0;

    const draw = (t: number) => {
      paths.forEach((path, k) => {
        let d = "";
        for (let i = 0; i <= STEPS; i++) {
          const x = (i / STEPS) * width;
          const passed = 1 / (1 + Math.exp(-(x - width / 2) / (width / 38)));
          const amplitude = gap * 0.52 * (1 - passed + passed * level.current);
          const wave =
            Math.sin(x * 0.021 + k * 1.7 + t * 0.0011) * 0.6 +
            Math.sin(x * 0.057 - k * 2.3 + t * 0.0017) * 0.4;
          d += `${i ? "L" : "M"}${x.toFixed(1)},${(gap * (k + 0.5) + amplitude * wave).toFixed(1)}`;
        }
        path.setAttribute("d", d);
      });
    };

    const tick = (t: number) => {
      frame = requestAnimationFrame(tick);
      if (t - last < FRAME_MS) return;
      last = t;
      level.current += (open - level.current) * 0.14;
      draw(t);
    };
    const settle = () => {
      cancelAnimationFrame(frame);
      level.current = open;
      draw(last);
    };
    const update = () => {
      cancelAnimationFrame(frame);
      if (still.matches || !document.hasFocus()) settle();
      else frame = requestAnimationFrame(tick);
    };

    update();
    window.addEventListener("focus", update);
    window.addEventListener("blur", update);
    still.addEventListener("change", update);
    return () => {
      cancelAnimationFrame(frame);
      window.removeEventListener("focus", update);
      window.removeEventListener("blur", update);
      still.removeEventListener("change", update);
    };
  }, [open, lines, width, height]);

  return (
    <svg
      ref={svg}
      className="waves"
      viewBox={`0 0 ${width} ${height}`}
      preserveAspectRatio="none"
      aria-hidden="true"
    >
      {Array.from({ length: lines }, (_, i) => (
        <path key={i} />
      ))}
    </svg>
  );
}
