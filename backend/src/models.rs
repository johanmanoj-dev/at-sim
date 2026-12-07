use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct SyncRequest {
    pub username: String,
    pub password: String,
    pub semester: Option<String>,
    pub month: Option<String>,
    pub year: Option<String>,
    pub session_token: Option<String>,
    pub quick: Option<bool>,
}

#[derive(Debug, Deserialize, TS)]
#[ts(export)]
pub struct CalendarRequest {
    pub username: String,
    pub password: String,
    pub semester: String,
    pub month: String,
    pub year: String,
    pub session_token: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SelectOption {
    pub value: String,
    pub label: String,
    pub selected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SubjectAttendance {
    pub code: String,
    pub name: String,
    pub subject_type: String,
    pub teacher: String,
    pub attended: u32,
    pub total: u32,
    pub percentage: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum SlotKind {
    Theory,
    Practical,
    Ta,
    Elective,
    Free,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TimetableSlot {
    pub period: u8,
    pub time_range: String,
    pub raw_text: String,
    pub kind: SlotKind,
    pub subject_code: Option<String>,
    pub subject_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TimetableDay {
    /// "Monday", "Tuesday", "Wednesday", "Thursday", "Friday"
    pub day: String,
    pub slots: Vec<TimetableSlot>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub enum CellStatus {
    Present,
    Absent,
    DutyLeave,
    Leave,
    OnDuty,
    Suspension,
    Special,
    Holiday,
    Empty,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CalendarCell {
    pub period: u8,
    pub status: CellStatus,
    pub raw_text: String,
    pub subject_code: Option<String>,
    pub subject_name: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CalendarDay {
    pub day: u8,
    pub label: String,
    pub is_sunday: bool,
    pub is_holiday: bool,
    pub cells: Vec<CalendarCell>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct CalendarGrid {
    pub semester: String,
    pub month: u8,
    pub year: u16,
    pub periods: Vec<String>,
    pub days: Vec<CalendarDay>,
}

#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SyncResponse {
    pub session_token: Option<String>,
    pub student_name: String,
    pub current_semester: String,
    pub semesters: Vec<SelectOption>,
    pub available_months: Vec<SelectOption>,
    pub available_years: Vec<SelectOption>,
    pub overall_attended: u32,
    pub overall_total: u32,
    pub overall_percentage: f64,
    pub duty_leave_count: u32,
    pub subjects: Vec<SubjectAttendance>,
    pub timetable: Vec<TimetableDay>,
    pub calendar: CalendarGrid,
}
