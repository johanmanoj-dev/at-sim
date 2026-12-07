import type { CalendarGrid, SavedCredentials, SyncResponse } from "./types";

const CREDS_KEY = "at_sim_credentials_v1";
const SNAPSHOT_KEY = "at_sim_snapshot_v1";
const SNAPSHOT_OWNER_KEY = "at_sim_snapshot_owner_v1";
const CALENDARS_KEY = "at_sim_calendars_v1";

function isRecord(val: unknown): val is Record<string, unknown> {
  return typeof val === "object" && val !== null && !Array.isArray(val);
}

export function loadCredentials(): SavedCredentials | null {
  try {
    const raw = localStorage.getItem(CREDS_KEY);
    if (!raw) return null;
    const parsed: unknown = JSON.parse(raw);
    if (
      isRecord(parsed) &&
      typeof parsed.username === "string" &&
      parsed.username.length > 0 &&
      typeof parsed.password === "string" &&
      parsed.password.length > 0
    ) {
      return { username: parsed.username, password: parsed.password };
    }
    return null;
  } catch {
    return null;
  }
}

export function saveCredentials(creds: SavedCredentials): void {
  localStorage.setItem(CREDS_KEY, JSON.stringify(creds));
}

export function clearCredentials(): void {
  localStorage.removeItem(CREDS_KEY);
}

export function loadSnapshotOwner(): string | null {
  try {
    return localStorage.getItem(SNAPSHOT_OWNER_KEY);
  } catch {
    return null;
  }
}

export function loadSnapshot(): SyncResponse | null {
  try {
    const raw = localStorage.getItem(SNAPSHOT_KEY);
    if (!raw) return null;
    const parsed: unknown = JSON.parse(raw);
    if (
      isRecord(parsed) &&
      typeof parsed.student_name === "string" &&
      typeof parsed.current_semester === "string" &&
      Array.isArray(parsed.subjects) &&
      Array.isArray(parsed.timetable) &&
      isRecord(parsed.calendar)
    ) {
      return parsed as unknown as SyncResponse;
    }
    return null;
  } catch {
    return null;
  }
}

export function saveSnapshot(data: SyncResponse, owner?: string): void {
  if (owner) {
    localStorage.setItem(SNAPSHOT_OWNER_KEY, owner);
  }
  localStorage.setItem(SNAPSHOT_KEY, JSON.stringify(data));
}

export function clearSnapshot(): void {
  localStorage.removeItem(SNAPSHOT_KEY);
  localStorage.removeItem(SNAPSHOT_OWNER_KEY);
  localStorage.removeItem(CALENDARS_KEY);
}

export function monthKey(
  semester: string,
  year: number,
  month: number,
  owner?: string | null
): string {
  const userPrefix = owner ? `${owner}:` : "";
  return `${userPrefix}${semester}:${year}-${String(month).padStart(2, "0")}`;
}

export function loadCachedCalendars(): Record<string, CalendarGrid> {
  try {
    const raw = localStorage.getItem(CALENDARS_KEY);
    if (!raw) return {};
    const parsed: unknown = JSON.parse(raw);
    if (!isRecord(parsed)) return {};
    const out: Record<string, CalendarGrid> = {};
    for (const [k, v] of Object.entries(parsed)) {
      if (
        isRecord(v) &&
        typeof v.semester === "string" &&
        typeof v.month === "number" &&
        typeof v.year === "number" &&
        Array.isArray(v.days)
      ) {
        out[k] = v as unknown as CalendarGrid;
      }
    }
    return out;
  } catch {
    return {};
  }
}

export function saveCachedCalendar(grid: CalendarGrid, owner?: string | null): void {
  const existing = loadCachedCalendars();
  existing[monthKey(grid.semester, grid.year, grid.month, owner)] = grid;
  localStorage.setItem(CALENDARS_KEY, JSON.stringify(existing));
}
