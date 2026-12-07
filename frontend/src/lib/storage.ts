import type { CalendarGrid, SavedCredentials, SyncResponse } from "./types";

const CREDS_KEY = "at_sim_credentials_v1";
const SNAPSHOT_KEY = "at_sim_snapshot_v1";
const CALENDARS_KEY = "at_sim_calendars_v1";

export function loadCredentials(): SavedCredentials | null {
  try {
    const raw = localStorage.getItem(CREDS_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as SavedCredentials;
    if (parsed.username && parsed.password) return parsed;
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

export function loadSnapshot(): SyncResponse | null {
  try {
    const raw = localStorage.getItem(SNAPSHOT_KEY);
    if (!raw) return null;
    return JSON.parse(raw) as SyncResponse;
  } catch {
    return null;
  }
}

export function saveSnapshot(data: SyncResponse): void {
  localStorage.setItem(SNAPSHOT_KEY, JSON.stringify(data));
}

export function clearSnapshot(): void {
  localStorage.removeItem(SNAPSHOT_KEY);
  localStorage.removeItem(CALENDARS_KEY);
}

export function monthKey(semester: string, year: number, month: number): string {
  return `${semester}:${year}-${String(month).padStart(2, "0")}`;
}

export function loadCachedCalendars(): Record<string, CalendarGrid> {
  try {
    const raw = localStorage.getItem(CALENDARS_KEY);
    if (!raw) return {};
    return JSON.parse(raw) as Record<string, CalendarGrid>;
  } catch {
    return {};
  }
}

export function saveCachedCalendar(grid: CalendarGrid): void {
  const existing = loadCachedCalendars();
  existing[monthKey(grid.semester, grid.year, grid.month)] = grid;
  localStorage.setItem(CALENDARS_KEY, JSON.stringify(existing));
}
