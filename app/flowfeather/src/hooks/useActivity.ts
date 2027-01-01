import { useCallback, useEffect, useRef, useState } from "react";
import type { ActivitySummary } from "../api";
import { CONNECTION_ERROR } from "../api";

export type ActivityStatus =
  | { phase: "loading" }
  | { phase: "error"; message: string }
  | { phase: "empty"; refreshedAt: Date | null }
  | { phase: "ready"; summary: ActivitySummary; refreshedAt: Date | null };

function messageOf(error: unknown): string {
  if (error instanceof Error && error.message) return error.message;
  return CONNECTION_ERROR;
}

export function useActivity(
  fetcher: () => Promise<ActivitySummary>,
  options: {
    enabled: boolean;
    pollMs?: number;
    requestKey: string;
    initialSummary?: ActivitySummary | null;
  },
) {
  const { enabled, pollMs, requestKey, initialSummary = null } = options;
  const [status, setStatus] = useState<ActivityStatus>(() => {
    if (!initialSummary) return { phase: "loading" };
    if (initialSummary.entries.length === 0) return { phase: "empty", refreshedAt: null };
    return { phase: "ready", summary: initialSummary, refreshedAt: null };
  });
  const [tick, setTick] = useState(0);
  const keyRef = useRef<string | null>(null);
  const fetcherRef = useRef(fetcher);

  useEffect(() => {
    fetcherRef.current = fetcher;
  }, [fetcher]);

  const refresh = useCallback(() => {
    setTick((value) => value + 1);
  }, []);

  useEffect(() => {
    if (!enabled) return;

    let cancelled = false;
    const previousKey = keyRef.current;
    keyRef.current = requestKey;
    if (previousKey !== null && previousKey !== requestKey) {
      setStatus({ phase: "loading" });
    }

    async function load() {
      try {
        const summary = await fetcherRef.current();
        if (cancelled) return;
        const refreshedAt = new Date();
        if (summary.entries.length === 0) {
          setStatus({ phase: "empty", refreshedAt });
        } else {
          setStatus({ phase: "ready", summary, refreshedAt });
        }
      } catch (error) {
        if (cancelled) return;
        setStatus({ phase: "error", message: messageOf(error) });
      }
    }

    void load();

    if (!pollMs) {
      return () => {
        cancelled = true;
      };
    }

    const id = window.setInterval(() => {
      void load();
    }, pollMs);

    return () => {
      cancelled = true;
      window.clearInterval(id);
    };
  }, [enabled, pollMs, requestKey, tick]);

  return { status, refresh };
}
