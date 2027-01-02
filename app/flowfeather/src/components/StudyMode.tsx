import { useEffect, useState } from "react";
import { Plus } from "lucide-react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { startFlock, stopFlock, unlockAudio } from "../corella";

const MAX_TABS = 2;
const GRACE_MS = 5000;

type ActiveWindow = [process: string, title: string] | null;

// Drops the parts of a browser title that change on their own.
const clean = (title: string) =>
  title.replace(/^\(\d+\+?\)\s*/, "").replace(/ and \d+ more pages?/, "").trim();

const SITES = ["YouTube", "ChatGPT", "Claude", "GitHub", "Google Docs", "Wikipedia", "Coursera", "Udemy", "Stack Overflow", "Moodle"];
const APPS: Record<string, string> = {
  brave: "Brave", chrome: "Chrome", msedge: "Edge", firefox: "Firefox", opera: "Opera",
  code: "VS Code", winword: "Word", powerpnt: "PowerPoint", acrobat: "Acrobat",
};
const BROWSERS = ["brave", "chrome", "msedge", "firefox", "opera"];

// Never minimized, so there is always a way back to Flowfeather or out of it.
const SAFE = ["flowfeather", "explorer", "taskmgr", "searchhost", "startmenuexperiencehost", "shellexperiencehost", "lockapp"];

const processId = (path: string) => path.split(/[\\/]/).pop()!.toLowerCase().replace(/\.exe$/, "");

type Item = { key: string; name: string };

// A known site is allowed as a whole, a desktop program by its process, any other tab by its title.
function identify(path: string, title: string): Item {
  const id = path.split(/[\\/]/).pop()!.toLowerCase().replace(/\.exe$/, "");
  const app = APPS[id] ?? id.charAt(0).toUpperCase() + id.slice(1);
  if (!BROWSERS.includes(id)) return { key: id, name: app };
  const page = clean(title);
  const site = SITES.find((s) => new RegExp(`(^|[-–—|] )${s}( [-–—|]|$)`).test(page));
  if (site) return { key: `site:${site}`, name: site };
  const parts = page.split(/ [-–—|] /);
  if (parts.length > 1) parts.pop(); // the browser's own name
  return { key: page, name: `${parts[parts.length - 1].slice(0, 30)} (${app})` };
}

export function StudyMode() {
  const [allowed, setAllowed] = useState<Item[]>([]);
  const [countdown, setCountdown] = useState(0);
  const [active, setActive] = useState(false);
  const [strict, setStrict] = useState(false);
  const [away, setAway] = useState(false);

  // Counts down while the user switches to the tab, then saves its title.
  useEffect(() => {
    if (countdown === 0) return;
    const id = window.setTimeout(async () => {
      if (countdown === 1) {
        const current = await invoke<ActiveWindow>("active_window");
        if (current && !current[0].toLowerCase().includes("flowfeather") && current[1]) {
          const item = identify(current[0], current[1]);
          setAllowed((list) => (list.some((i) => i.key === item.key) ? list : [...list, item].slice(0, MAX_TABS)));
        }
      }
      setCountdown(countdown - 1);
    }, 1000);
    return () => window.clearTimeout(id);
  }, [countdown]);

  useEffect(() => {
    if (!active) return;
    let cancelled = false;
    let awaySince = 0;
    let blockedSince = 0;

    async function check() {
      const current = await invoke<ActiveWindow>("active_window");
      if (cancelled || !current) return;
      const [process, title] = current;
      const ok = process.toLowerCase().includes("flowfeather") || allowed.some((i) => i.key === identify(process, title).key);
      awaySince = ok ? 0 : awaySince || Date.now();
      const alarm = !ok && Date.now() - awaySince >= GRACE_MS;
      if (alarm) startFlock("study");
      else stopFlock("study");
      setAway(alarm);

      // A browser gets a few seconds so the user can switch back to an allowed tab.
      const id = processId(process);
      blockedSince = ok || SAFE.includes(id) ? 0 : blockedSince || Date.now();
      const delay = BROWSERS.includes(id) ? GRACE_MS : 0;
      if (strict && blockedSince && Date.now() - blockedSince >= delay) {
        await invoke("minimize_window", { title });
        blockedSince = 0;
      }
    }

    // A worker timer keeps running while the window is in the background.
    const url = URL.createObjectURL(new Blob(["setInterval(() => postMessage(0), 1000)"], { type: "text/javascript" }));
    const worker = new Worker(url);
    URL.revokeObjectURL(url);
    worker.onmessage = () => void check();

    return () => {
      cancelled = true;
      worker.terminate();
      stopFlock("study");
      setAway(false);
    };
  }, [active, allowed, strict]);

  if (!isTauri()) return null;

  const button = "inline-flex h-11 items-center rounded-full px-5 text-sm font-semibold disabled:opacity-50";

  return (
    <section className={`mb-8 rounded-3xl border-2 p-5 ${away ? "border-danger bg-danger-soft" : "border-line bg-panel"}`}>
      <h2 className="text-lg font-semibold text-ink">Study mode</h2>
      <p className="text-sm text-muted" role="status">
        {away
          ? "Not focused! Go back to your study tabs."
          : countdown > 0
            ? `Switch to your study tab now… ${countdown}`
            : active
              ? "Focused."
              : "Add up to 2 study tabs, then start."}
      </p>
      <ul className="my-3 space-y-2">
        {allowed.map((item) => (
          <li key={item.key} className="flex items-center justify-between gap-3 text-sm font-medium text-ink">
            <span className="truncate">{item.name}</span>
            <button type="button" disabled={active} aria-label={`Remove ${item.name}`}
              className={`${button} border border-line`}
              onClick={() => setAllowed(allowed.filter((i) => i.key !== item.key))}>
              Remove
            </button>
          </li>
        ))}
      </ul>
      <label className="mb-3 flex min-h-11 items-center gap-3 text-sm text-ink">
        <input type="checkbox" className="size-5 accent-accent" checked={strict} disabled={active}
          onChange={(event) => setStrict(event.target.checked)} />
        Strict mode: minimize everything else
      </label>
      <div className="flex flex-wrap items-center gap-3">
        <button type="button" aria-label="Add tab" title="Add tab"
          className="grid size-11 place-items-center rounded-full border border-line text-ink disabled:opacity-50"
          disabled={active || countdown > 0 || allowed.length >= MAX_TABS} onClick={() => setCountdown(5)}>
          <Plus className="size-5" />
        </button>
        <button type="button" className={`${button} bg-accent text-accent-ink`}
          disabled={!active && (allowed.length === 0 || countdown > 0)}
          onClick={() => {
            unlockAudio();
            setActive(!active);
          }}>
          {active ? "Stop studying" : "Start studying"}
        </button>
      </div>
    </section>
  );
}
