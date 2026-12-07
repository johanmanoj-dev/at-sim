import type {
  CalendarGrid,
  CellStatus,
  SubjectAttendance,
  TimetableDay,
  TimetableSlot
} from "./types";

export const WEEKDAYS = ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday"] as const;
export type WeekdayName = (typeof WEEKDAYS)[number];

const DAY_NAMES = [
  "Sunday",
  "Monday",
  "Tuesday",
  "Wednesday",
  "Thursday",
  "Friday",
  "Saturday"
] as const;

export const MONTH_NAMES = [
  "January",
  "February",
  "March",
  "April",
  "May",
  "June",
  "July",
  "August",
  "September",
  "October",
  "November",
  "December"
];

export interface DisplayCell {
  key: string; // "YYYY-MM-DD:period"
  period: number;
  status: CellStatus;
  isPredicted: boolean;
  isSimulatedAbsent: boolean;
  isInteractive: boolean;
  subjectCode: string | null;
  subjectName: string | null;
  rawText: string;
}

export interface DisplayDayRow {
  day: number;
  dateStr: string; // "YYYY-MM-DD"
  weekday: string;
  isSunday: boolean;
  isSaturday: boolean;
  isHoliday: boolean;
  isWeekendBlank: boolean;
  cells: DisplayCell[];
}

export interface SimulatedSubjectRow extends SubjectAttendance {
  simAttended: number;
  simTotal: number;
  simPercentage: number;
  simAbsentAdded: number;
  deltaPercentage: number;
  safeBunks: number;
  classesNeeded75: number;
}

export function formatDateStr(year: number, month: number, day: number): string {
  return `${year}-${String(month).padStart(2, "0")}-${String(day).padStart(2, "0")}`;
}

export function getWeekdayName(year: number, month: number, day: number): string {
  const d = new Date(year, month - 1, day);
  return DAY_NAMES[d.getDay()];
}

export function daysInMonth(year: number, month: number): number {
  return new Date(year, month, 0).getDate();
}

export function ordinalDay(day: number): string {
  const mod100 = day % 100;
  if (mod100 >= 11 && mod100 <= 13) return `${day}th`;
  switch (day % 10) {
    case 1:
      return `${day}st`;
    case 2:
      return `${day}nd`;
    case 3:
      return `${day}rd`;
    default:
      return `${day}th`;
  }
}

export function shortSubjectLabel(code: string | null, name: string | null): string {
  const cleaned = name?.trim();
  if (cleaned) return cleaned;
  return code?.trim() ?? "";
}

function findTimetableSlot(
  timetable: TimetableDay[],
  weekday: string,
  period: number
): TimetableSlot | undefined {
  const dayObj = timetable.find((d) => d.day.toLowerCase() === weekday.toLowerCase());
  return dayObj?.slots.find((s) => s.period === period);
}

/**
 * Builds the 1..N day rows for a month, merging real Etlab markings with
 * greyed-out timetable predictions on every empty Mon-Fri Period 1-7 slot.
 */
export function buildDisplayMonth(
  year: number,
  month: number,
  etlabGrid: CalendarGrid | null,
  timetable: TimetableDay[],
  simulatedMap: Record<string, { code: string | null; name: string | null }>,
  saturdayOverrides: Record<string, WeekdayName>,
  subjects: SubjectAttendance[] = []
): DisplayDayRow[] {
  const subjectNameByCode = new Map(subjects.map((s) => [s.code, s.name]));
  const totalDays = daysInMonth(year, month);
  const rows: DisplayDayRow[] = [];

  for (let day = 1; day <= totalDays; day++) {
    const dateStr = formatDateStr(year, month, day);
    const weekday = getWeekdayName(year, month, day);
    const isSunday = weekday === "Sunday";
    const isSaturday = weekday === "Saturday";
    const etlabDay = etlabGrid?.days.find((d) => d.day === day);
    const isHoliday = Boolean(etlabDay?.is_holiday);

    const hasActualSaturdayMarkings =
      isSaturday &&
      Boolean(
        etlabDay?.cells.some(
          (c) => c.status !== "Empty" && c.status !== "Holiday"
        )
      );

    const satOverrideWeekday = isSaturday ? saturdayOverrides[dateStr] : undefined;

    if (isSunday || isHoliday || (isSaturday && !hasActualSaturdayMarkings && !satOverrideWeekday)) {
      rows.push({
        day,
        dateStr,
        weekday,
        isSunday,
        isSaturday,
        isHoliday,
        isWeekendBlank: isSunday || (isSaturday && !hasActualSaturdayMarkings && !satOverrideWeekday),
        cells: []
      });
      continue;
    }

    const effectiveWeekday = satOverrideWeekday ?? weekday;
    const cells: DisplayCell[] = [];

    for (let period = 1; period <= 7; period++) {
      const key = `${dateStr}:${period}`;
      const etlabCell = etlabDay?.cells.find((c) => c.period === period);
      const hasEtlabMarking =
        etlabCell !== undefined &&
        etlabCell.status !== "Empty" &&
        etlabCell.status !== "Holiday";

      if (hasEtlabMarking && etlabCell) {
        const resolvedName =
          (etlabCell.subject_code ? subjectNameByCode.get(etlabCell.subject_code) : undefined) ??
          etlabCell.subject_name;
        cells.push({
          key,
          period,
          status: etlabCell.status,
          isPredicted: false,
          isSimulatedAbsent: false,
          isInteractive: false,
          subjectCode: etlabCell.subject_code,
          subjectName: resolvedName,
          rawText: etlabCell.raw_text
        });
        continue;
      }

      // Empty / pending / future Mon-Fri (or overridden Saturday): fill with timetable prediction
      const ttSlot = findTimetableSlot(timetable, effectiveWeekday, period);
      if (!ttSlot || ttSlot.kind === "Free") {
        cells.push({
          key,
          period,
          status: "Empty",
          isPredicted: false,
          isSimulatedAbsent: false,
          isInteractive: false,
          subjectCode: null,
          subjectName: null,
          rawText: ""
        });
        continue;
      }

      const isSim = Boolean(simulatedMap[key]);
      const resolvedName =
        (ttSlot.subject_code ? subjectNameByCode.get(ttSlot.subject_code) : undefined) ??
        ttSlot.subject_name;
      cells.push({
        key,
        period,
        status: "Empty",
        isPredicted: true,
        isSimulatedAbsent: isSim,
        isInteractive: true,
        subjectCode: ttSlot.subject_code,
        subjectName: resolvedName,
        rawText: ttSlot.raw_text
      });
    }

    rows.push({
      day,
      dateStr,
      weekday,
      isSunday,
      isSaturday,
      isHoliday,
      isWeekendBlank: false,
      cells
    });
  }

  return rows;
}

export function computeBunkMargin(attended: number, total: number): {
  safeBunks: number;
  classesNeeded75: number;
} {
  if (total === 0) return { safeBunks: 0, classesNeeded75: 0 };
  const pct = (attended / total) * 100;
  if (pct >= 75) {
    const safe = Math.floor((attended - 0.75 * total) / 0.75);
    return { safeBunks: Math.max(0, safe), classesNeeded75: 0 };
  }
  const needed = Math.ceil((0.75 * total - attended) / 0.25);
  return { safeBunks: 0, classesNeeded75: Math.max(0, needed) };
}

/**
 * Option A simulation math: only simulated red slots add to `total`.
 */
export function computeSimulatedSubjects(
  subjects: SubjectAttendance[],
  simulatedMap: Record<string, { code: string | null; name: string | null }>
): SimulatedSubjectRow[] {
  const countsByCode = new Map<string, number>();

  for (const entry of Object.values(simulatedMap)) {
    if (entry.code) {
      countsByCode.set(entry.code, (countsByCode.get(entry.code) ?? 0) + 1);
    }
  }

  return subjects.map((s) => {
    const simAbsentAdded = countsByCode.get(s.code) ?? 0;
    const simAttended = s.attended;
    const simTotal = s.total + simAbsentAdded;
    const simPercentage = simTotal > 0 ? (simAttended / simTotal) * 100 : 0;
    const { safeBunks, classesNeeded75 } = computeBunkMargin(simAttended, simTotal);

    return {
      ...s,
      simAttended,
      simTotal,
      simPercentage,
      simAbsentAdded,
      deltaPercentage: simPercentage - s.percentage,
      safeBunks,
      classesNeeded75
    };
  });
}
