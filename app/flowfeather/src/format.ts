export function formatDuration(minutes: number): string {
  if (!Number.isFinite(minutes)) return "—";
  const sign = minutes < 0 ? "−" : "";
  const whole = Math.round(Math.abs(minutes));
  const hours = Math.floor(whole / 60);
  const rest = whole % 60;
  if (hours === 0) return `${sign}${rest} min`;
  if (rest === 0) return `${sign}${hours} h`;
  return `${sign}${hours} h ${rest} min`;
}

export function formatRawMinutes(minutes: number): string {
  if (!Number.isFinite(minutes)) return "—";
  const text = Number.isInteger(minutes) ? String(minutes) : String(Math.round(minutes * 10) / 10);
  return `${text} ${text === "1" ? "minute" : "minutes"}`;
}

export function formatShare(part: number, total: number): { label: string; width: number } {
  if (!Number.isFinite(part) || !Number.isFinite(total) || total <= 0) {
    return { label: "0%", width: 0 };
  }
  const pct = (part / total) * 100;
  const width = Math.min(100, Math.max(0, pct));
  if (pct > 0 && pct < 1) return { label: "<1%", width };
  return { label: `${Math.round(pct)}%`, width };
}

export function formatClock(date: Date): string {
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`;
}

export function formatTodayLabel(date: Date): string {
  return date.toLocaleDateString("en-US", { weekday: "long", month: "long", day: "numeric" });
}

export function toDateTimeLocal(date: Date): string {
  const pad = (value: number) => String(value).padStart(2, "0");
  return `${date.getFullYear()}-${pad(date.getMonth() + 1)}-${pad(date.getDate())}T${pad(date.getHours())}:${pad(date.getMinutes())}`;
}
