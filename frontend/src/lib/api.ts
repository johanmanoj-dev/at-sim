import type { CalendarGrid, CalendarRequest, SyncRequest, SyncResponse } from "./types";

export class ApiError extends Error {
  status: number;

  constructor(message: string, status: number) {
    super(message);
    this.name = "ApiError";
    this.status = status;
  }
}

async function postJson<TReq, TRes>(url: string, body: TReq): Promise<TRes> {
  const res = await fetch(url, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body)
  });

  if (!res.ok) {
    let message = `Request failed (HTTP ${res.status})`;
    try {
      const err = (await res.json()) as { error?: string };
      if (err.error) message = err.error;
    } catch {
      // ignore non-JSON body
    }
    throw new ApiError(message, res.status);
  }

  return (await res.json()) as TRes;
}

export function syncAttendance(req: SyncRequest): Promise<SyncResponse> {
  return postJson<SyncRequest, SyncResponse>("/api/sync", req);
}

export function fetchCalendarMonth(req: CalendarRequest): Promise<CalendarGrid> {
  return postJson<CalendarRequest, CalendarGrid>("/api/calendar", req);
}
