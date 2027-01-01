import { useEffect, useState } from "react";
import { Monitor, Moon, Sun } from "lucide-react";
import { applyTheme, readTheme, saveTheme, type Theme } from "../theme";

const options = [
  { value: "light", label: "Light", Icon: Sun },
  { value: "dark", label: "Dark", Icon: Moon },
  { value: "system", label: "System", Icon: Monitor },
] as const;

export function ThemeSwitch() {
  const [theme, setTheme] = useState<Theme>(readTheme);

  useEffect(() => {
    applyTheme(theme);
    const query = window.matchMedia("(prefers-color-scheme: dark)");
    const update = () => applyTheme(theme);
    query.addEventListener("change", update);
    return () => query.removeEventListener("change", update);
  }, [theme]);

  return (
    <div role="group" aria-label="Theme" className="inline-flex gap-1 rounded-full border border-line p-1">
      {options.map(({ value, label, Icon }) => (
        <button
          key={value}
          type="button"
          aria-label={label}
          title={label}
          aria-pressed={theme === value}
          onClick={() => {
            saveTheme(value);
            setTheme(value);
          }}
          className={`grid size-11 place-items-center rounded-full ${theme === value ? "bg-accent text-accent-ink" : "text-muted"}`}
        >
          <Icon className="size-4" />
        </button>
      ))}
    </div>
  );
}
