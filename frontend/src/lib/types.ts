export interface SyncRequest {
  username: string;
  password: string;
  semester?: string;
  month?: string;
  year?: string;
  session_token?: string;
  quick?: boolean;
}

export interface CalendarRequest {
  username: string;
  password: string;
  semester: string;
  month: string;
  year: string;
  session_token?: string;
}

export interface SelectOption {
  value: string;
  label: string;
  selected: boolean;
}

export interface SubjectAttendance {
  code: string;
  name: string;
  subject_type: string;
  teacher: string;
  attended: number;
  total: number;
  percentage: number;
}

export type SlotKind = "Theory" | "Practical" | "Ta" | "Elective" | "Free";

export interface TimetableSlot {
  period: number;
  time_range: string;
  raw_text: string;
  kind: SlotKind;
  subject_code: string | null;
  subject_name: string | null;
}

export interface TimetableDay {
  day: string;
  slots: TimetableSlot[];
}

export type CellStatus =
  | "Present"
  | "Absent"
  | "DutyLeave"
  | "Leave"
  | "OnDuty"
  | "Suspension"
  | "Special"
  | "Holiday"
  | "Empty";

export interface CalendarCell {
  period: number;
  status: CellStatus;
  raw_text: string;
  subject_code: string | null;
  subject_name: string | null;
}

export interface CalendarDay {
  day: number;
  label: string;
  is_sunday: boolean;
  is_holiday: boolean;
  cells: CalendarCell[];
}

export interface CalendarGrid {
  semester: string;
  month: number;
  year: number;
  periods: string[];
  days: CalendarDay[];
}

export interface SyncResponse {
  session_token?: string | null;
  student_name: string;
  current_semester: string;
  semesters: SelectOption[];
  available_months: SelectOption[];
  available_years: SelectOption[];
  overall_attended: number;
  overall_total: number;
  overall_percentage: number;
  duty_leave_count: number;
  subjects: SubjectAttendance[];
  timetable: TimetableDay[];
  calendar: CalendarGrid;
}

export interface SavedCredentials {
  username: string;
  password: string;
}
