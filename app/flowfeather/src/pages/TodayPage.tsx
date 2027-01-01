import { useCallback } from "react";
import { fetchToday, initialToday, mockMode } from "../api";
import { SummaryView } from "../components/SummaryView";
import { formatTodayLabel } from "../format";
import { useActivity } from "../hooks/useActivity";

export function TodayPage() {
  const fetcher = useCallback(() => fetchToday(), []);
  const { status, refresh } = useActivity(fetcher, {
    enabled: true,
    pollMs: 30_000,
    requestKey: "today",
    initialSummary: initialToday(),
  });
  const todayLabel = formatTodayLabel(new Date());

  return (
    <section className="flex flex-col gap-8">
      <header className="flex flex-col gap-2">
        <p className="text-sm font-semibold text-accent" suppressHydrationWarning>
          {todayLabel}
        </p>
        <h1 className="font-display text-4xl font-semibold tracking-tight text-ink">Your day in flow</h1>
        <p className="max-w-xl text-base leading-normal text-muted">
          Active time since the start of the day. The list updates every 30 seconds.
        </p>
        {mockMode ? <p className="text-sm text-faint">Showing sample data.</p> : null}
      </header>
      <SummaryView status={status} onRefresh={refresh} />
    </section>
  );
}
