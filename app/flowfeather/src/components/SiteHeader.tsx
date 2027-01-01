import { NavLink } from "react-router-dom";
import { ThemeSwitch } from "./ThemeSwitch";

const item =
  "inline-flex h-11 items-center rounded-lg px-4 text-sm font-medium transition-colors duration-150";

function navClass(active: boolean) {
  return active ? `${item} bg-accent text-accent-ink shadow-sm` : `${item} text-muted hover:text-ink`;
}

export function SiteHeader() {
  return (
    <header className="border-b border-line bg-panel">
      <div className="mx-auto flex w-full max-w-3xl flex-col items-start gap-4 px-4 py-4 sm:flex-row sm:items-center sm:justify-between">
        <NavLink to="/today" className="inline-flex items-center gap-2 font-display text-2xl font-semibold tracking-tight text-ink">
          <img src="/favicon.svg" alt="" className="size-9" />
          Flowfeather
        </NavLink>
        <nav aria-label="Main" className="flex gap-2">
          <NavLink to="/today" className={({ isActive }) => navClass(isActive)}>
            Today
          </NavLink>
          <NavLink to="/range" className={({ isActive }) => navClass(isActive)}>
            Date range
          </NavLink>
        </nav>
        <ThemeSwitch />
      </div>
    </header>
  );
}
