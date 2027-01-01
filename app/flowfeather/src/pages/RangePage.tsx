import { useCallback, useEffect, useState, type FormEvent } from "react";
import { fetchRange, mockMode } from "../api";
import { SummaryView } from "../components/SummaryView";
import { toDateTimeLocal } from "../format";
import { useActivity } from "../hooks/useActivity";

const INVALID_RANGE = "The start time cannot be after the end time.";
const INVALID_DATE = "Enter a valid date.";

function startOfLocalDay(date: Date): Date {
  const copy = new Date(date);
  copy.setHours(0, 0, 0, 0);
  return copy;
}

export function RangePage() {
  const [fromValue, setFromValue] = useState("");
  const [toValue, setToValue] = useState("");
  const [formError, setFormError] = useState<string | null>(null);
  const [query, setQuery] = useState<{ from: number; to: number } | null>(null);

  useEffect(() => {
    const now = new Date();
    setFromValue(toDateTimeLocal(startOfLocalDay(now)));
    setToValue(toDateTimeLocal(now));
  }, []);

  const fetcher = useCallback(() => {
    if (!query) return Promise.reject(new Error(INVALID_DATE));
    return fetchRange(query.from, query.to);
  }, [query]);

  const { status, refresh } = useActivity(fetcher, {
    enabled: query !== null,
    requestKey: query ? `${query.from}:${query.to}` : "idle",
  });

  function onSubmit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    const from = new Date(fromValue).getTime();
    const to = new Date(toValue).getTime();
    if (Number.isNaN(from) || Number.isNaN(to)) {
      setFormError(INVALID_DATE);
      setQuery(null);
      return;
    }
    if (from > to) {
      setFormError(INVALID_RANGE);
      setQuery(null);
      return;
    }
    setFormError(null);
    setQuery({ from, to });
  }

  return (
    <section className="flex flex-col gap-8">
      <header className="flex flex-col gap-2">
        <h1 className="font-display text-4xl font-semibold tracking-tight text-ink">Date range</h1>
        <p className="max-w-xl text-base leading-normal text-muted">
          Pick a start and end time, then press Show activity.
        </p>
        {mockMode ? <p className="text-sm text-faint">Showing sample data.</p> : null}
      </header>

      <form onSubmit={onSubmit} className="rounded-3xl border border-line bg-panel p-4">
        <div className="grid gap-4 sm:grid-cols-2">
          <label className="flex flex-col gap-2 text-sm font-medium text-ink">
            From
            <input
              type="datetime-local"
              value={fromValue}
              onChange={(event) => setFromValue(event.target.value)}
              required
              className="h-11 rounded-lg border border-line bg-canvas px-3 font-sans text-base text-ink"
            />
          </label>
          <label className="flex flex-col gap-2 text-sm font-medium text-ink">
            To
            <input
              type="datetime-local"
              value={toValue}
              onChange={(event) => setToValue(event.target.value)}
              required
              className="h-11 rounded-lg border border-line bg-canvas px-3 font-sans text-base text-ink"
            />
          </label>
        </div>
        {formError ? (
          <p className="mt-4 text-sm text-danger" role="alert">
            {formError}
          </p>
        ) : null}
        <button
          type="submit"
          className="mt-4 inline-flex h-11 items-center rounded-lg bg-accent px-4 text-sm font-medium text-accent-ink"
        >
          Show activity
        </button>
      </form>

      {query ? <SummaryView status={status} onRefresh={refresh} /> : null}
    </section>
  );
}
