export const API_BASE = "http://localhost:14200";

export const CONNECTION_ERROR =
  "Could not connect to the backend. Check that the app is running.";

export type ActivityEntry = {
  process_name: string;
  duration_minutes: number;
};

export type ActivitySummary = {
  total_active_minutes: number;
  entries: ActivityEntry[];
};

export const mockMode = import.meta.env.VITE_USE_MOCK === "true";

const MOCK_TODAY: ActivitySummary = {
  total_active_minutes: 245,
  entries: [
    { process_name: "chrome.exe", duration_minutes: 98 },
    { process_name: "Code.exe", duration_minutes: 76 },
    { process_name: "explorer.exe", duration_minutes: 31 },
    { process_name: "Spotify.exe", duration_minutes: 22 },
    { process_name: "WINWORD.EXE", duration_minutes: 18 },
  ],
};

const MOCK_RANGE: ActivitySummary = {
  total_active_minutes: 128,
  entries: [
    { process_name: "Code.exe", duration_minutes: 70 },
    { process_name: "chrome.exe", duration_minutes: 40 },
    { process_name: "WindowsTerminal.exe", duration_minutes: 18 },
  ],
};

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null;
}

function isActivitySummary(value: unknown): value is ActivitySummary {
  if (!isRecord(value)) return false;
  if (typeof value.total_active_minutes !== "number" || !Number.isFinite(value.total_active_minutes)) {
    return false;
  }
  if (!Array.isArray(value.entries)) return false;
  return value.entries.every((entry) => {
    if (!isRecord(entry)) return false;
    return (
      typeof entry.process_name === "string" &&
      typeof entry.duration_minutes === "number" &&
      Number.isFinite(entry.duration_minutes)
    );
  });
}

function readError(value: unknown): string | null {
  if (!isRecord(value)) return null;
  if (typeof value.error !== "string") return null;
  const message = value.error.trim();
  return message.length > 0 ? message : null;
}

async function request(path: string, mock: ActivitySummary): Promise<ActivitySummary> {
  if (mockMode) return mock;

  let response: Response;
  try {
    response = await fetch(`${API_BASE}${path}`, { method: "GET", cache: "no-store" });
  } catch {
    throw new Error(CONNECTION_ERROR);
  }

  let body: unknown = null;
  try {
    body = await response.json();
  } catch {
    body = null;
  }

  if (!response.ok) {
    const message = readError(body);
    throw new Error(message ?? "Server error.");
  }

  if (!isActivitySummary(body)) {
    throw new Error("Unexpected response.");
  }

  return body;
}

export function initialToday(): ActivitySummary | null {
  return mockMode ? MOCK_TODAY : null;
}

export function fetchToday(): Promise<ActivitySummary> {
  return request("/api/activity/today", MOCK_TODAY);
}

export function fetchRange(from: number, to: number): Promise<ActivitySummary> {
  const params = new URLSearchParams({
    from: String(Math.trunc(from)),
    to: String(Math.trunc(to)),
  });
  return request(`/api/activity/range?${params.toString()}`, MOCK_RANGE);
}
