import { useEffect, useState } from "react";
import logo from "../../assets/logo.png";
const FILL_MS = 1400;
const FILL_CEILING = 0.9;
export default function Splash({ fading, done }: { fading: boolean; done: boolean }) {
  const [pct, setPct] = useState(0);
  useEffect(() => {
    const start = performance.now();
    let raf = 0;
    const tick = (now: number) => {
      const t = Math.min(1, (now - start) / FILL_MS);
      setPct(FILL_CEILING * (1 - Math.pow(1 - t, 3)));
      if (t < 1) raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, []);
  useEffect(() => {
    if (done) setPct(1);
  }, [done]);
  return (
    <div className={`boot-splash ${fading ? "boot-splash-out" : ""}`}>
      <img src={logo} className="boot-logo" alt="" draggable={false} />
      <div className="boot-bar">
        <span
          style={{
            width: `${pct * 100}%`,
            transition: done ? "width 0.3s ease-out" : "none",
          }}
        />
      </div>
    </div>
  );
}
