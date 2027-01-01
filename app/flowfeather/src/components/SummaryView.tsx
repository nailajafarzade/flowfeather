import { RefreshCw } from "lucide-react";
import type { ActivityStatus } from "../hooks/useActivity";
import { formatClock, formatDuration, formatRawMinutes, formatShare } from "../format";

type SummaryViewProps = {
  status: ActivityStatus;
  onRefresh?: () => void;
};

const COLORS = ["#6d4aff", "#ff5d73", "#00b8a9", "#ffa41b", "#2f9bff", "#d946ef"];
const colorAt = (index: number) => COLORS[index % COLORS.length];

export function SummaryView({ status, onRefresh }: SummaryViewProps) {
  const refreshedAt =
    status.phase === "ready" || status.phase === "empty" ? status.refreshedAt : null;
  const summary = status.phase === "ready" ? status.summary : null;

  return (
    <div className="flex flex-col gap-6">
      <div className="hero rounded-3xl p-6 text-white">
        <div className="flex flex-wrap items-end justify-between gap-4">
          <div>
            {summary ? (
              <>
                <p className="text-sm font-medium">Total active time</p>
                <p className="mt-2 font-display text-stat font-semibold leading-none tracking-tight">
                  {formatDuration(summary.total_active_minutes)}
                </p>
                <p className="mt-2 text-sm">{formatRawMinutes(summary.total_active_minutes)}</p>
              </>
            ) : null}
          </div>
          <div className="flex flex-col items-start gap-2 sm:items-end">
            {refreshedAt ? <p className="text-sm">Last updated: {formatClock(refreshedAt)}</p> : null}
            {onRefresh ? (
              <button
                type="button"
                onClick={onRefresh}
                className="inline-flex h-11 items-center gap-2 rounded-full bg-white px-5 text-sm font-semibold text-[#3b1fb8]"
              >
                <RefreshCw className="size-4" aria-hidden="true" />
                Refresh
              </button>
            ) : null}
          </div>
        </div>
        {summary ? (
          <div className="mt-6 flex h-5 gap-1 overflow-hidden rounded-full bg-white/30 p-1" aria-hidden="true">
            {summary.entries.map((entry, index) => (
              <div
                key={`${entry.process_name}-${index}`}
                className="h-full rounded-full"
                style={{
                  width: `${formatShare(entry.duration_minutes, summary.total_active_minutes).width}%`,
                  background: colorAt(index),
                  boxShadow: "0 0 0 1px #fff",
                }}
              />
            ))}
          </div>
        ) : null}
      </div>

      {status.phase === "loading" ? (
        <div className="rounded-3xl border border-line bg-panel p-5" role="status" aria-live="polite">
          <p className="text-sm font-medium text-muted">Loading…</p>
          <div className="mt-4 flex flex-col gap-3">
            <div className="h-3 w-2/3 animate-pulse rounded-full bg-track" />
            <div className="h-3 w-full animate-pulse rounded-full bg-track" />
          </div>
        </div>
      ) : null}

      {status.phase === "error" ? (
        <div className="rounded-3xl border border-danger/30 bg-danger-soft p-5 text-danger" role="alert">
          <p className="text-sm">{status.message}</p>
        </div>
      ) : null}

      {status.phase === "empty" ? (
        <div className="rounded-3xl border border-line bg-panel p-5" role="status">
          <p className="text-base text-ink">No activity in this period.</p>
        </div>
      ) : null}

      {summary ? (
        <ul aria-label="Active time by app" className="flex flex-col gap-3">
          {summary.entries.map((entry, index) => {
            const share = formatShare(entry.duration_minutes, summary.total_active_minutes);
            const color = colorAt(index);
            return (
              <li
                key={`${entry.process_name}-${index}`}
                className="flex items-center gap-4 rounded-2xl border border-line bg-panel p-4"
              >
                <span
                  className="grid size-12 shrink-0 place-items-center rounded-xl text-xl font-semibold text-white"
                  style={{ background: color }}
                  aria-hidden="true"
                >
                  {entry.process_name.charAt(0).toUpperCase()}
                </span>
                <div className="min-w-0 flex-1">
                  <div className="flex flex-wrap justify-between gap-x-3">
                    <p className="font-semibold break-all text-ink">{entry.process_name}</p>
                    <p className="text-sm text-muted">
                      {formatDuration(entry.duration_minutes)}, {share.label}
                    </p>
                  </div>
                  <div
                    className="mt-2 h-2.5 overflow-hidden rounded-full bg-track"
                    role="meter"
                    aria-label={`${entry.process_name} share`}
                    aria-valuemin={0}
                    aria-valuemax={100}
                    aria-valuenow={Math.round(share.width)}
                  >
                    <div className="h-full rounded-full" style={{ width: `${share.width}%`, background: color }} />
                  </div>
                </div>
              </li>
            );
          })}
        </ul>
      ) : null}
    </div>
  );
}
