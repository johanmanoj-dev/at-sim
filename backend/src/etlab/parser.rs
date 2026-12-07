use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use regex::Regex;
use scraper::{ElementRef, Html, Selector};

use crate::error::AppError;
use crate::models::{
    CalendarCell, CalendarDay, CalendarGrid, CellStatus, SelectOption, SlotKind, SubjectAttendance,
    TimetableDay, TimetableSlot,
};

fn sel(pattern: &str) -> Selector {
    Selector::parse(pattern).expect("valid CSS selector")
}

fn clean_ws(input: &str) -> String {
    input.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn el_text(el: ElementRef<'_>) -> String {
    let joined = el.text().collect::<Vec<_>>().join(" ");
    clean_ws(&joined)
}

fn code_name_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^([A-Z0-9]{4,16})\s*-\s*(.+)$").expect("valid regex"))
}

fn fraction_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(\d+)\s*/\s*(\d+)").expect("valid regex"))
}

fn bracket_tag_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"\[(?:Theory|Practical|TA|Lab|Elective|[^\]]*)\].*$").expect("valid regex"))
}

fn day_num_re() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(\d+)").expect("valid regex"))
}

pub fn parse_hidden_inputs(html: &str) -> HashMap<String, String> {
    let doc = Html::parse_document(html);
    let mut hidden = HashMap::new();
    for inp in doc.select(&sel("input[type='hidden']")) {
        if let Some(name) = inp.value().attr("name") {
            let val = inp.value().attr("value").unwrap_or("").to_string();
            hidden.insert(name.to_string(), val);
        }
    }
    hidden
}

pub fn parse_login_error(html: &str) -> Option<String> {
    let doc = Html::parse_document(html);
    for selector_str in [".errorMessage", ".errorSummary", ".alert-danger", ".alert-error"] {
        if let Some(el) = doc.select(&sel(selector_str)).next() {
            let txt = clean_ws(&el.text().collect::<String>());
            if !txt.is_empty() {
                return Some(txt);
            }
        }
    }
    None
}

pub fn parse_student_name(html: &str) -> Option<String> {
    let doc = Html::parse_document(html);
    for a in doc.select(&sel("div#user-nav a.dropdown-toggle")) {
        let txt = clean_ws(&a.text().collect::<String>());
        if !txt.is_empty() && !txt.to_lowercase().starts_with("messages") {
            return Some(txt);
        }
    }
    None
}

pub fn find_attendance_dutyleave_href(html: &str) -> Result<String, AppError> {
    let doc = Html::parse_document(html);
    for a in doc.select(&sel("a[href]")) {
        let txt = clean_ws(&a.text().collect::<String>()).to_lowercase();
        if txt == "attendance by subject with dutyleave"
            || (txt.contains("attendance by subject") && txt.contains("duty"))
        {
            if let Some(href) = a.value().attr("href") {
                return Ok(href.to_string());
            }
        }
    }
    Err(AppError::Parse(
        "Could not find 'Attendance By Subject with dutyleave' link".into(),
    ))
}

pub fn parse_select_options(html: &str, select_name: &str) -> Vec<SelectOption> {
    let doc = Html::parse_document(html);
    let s = sel(&format!("select[name='{select_name}'] option"));
    doc.select(&s)
        .filter_map(|opt| {
            let value = opt.value().attr("value")?.to_string();
            if value.is_empty() {
                return None;
            }
            let label = clean_ws(&opt.text().collect::<String>());
            let selected = opt.value().attr("selected").is_some();
            Some(SelectOption {
                value,
                label,
                selected,
            })
        })
        .collect()
}

pub fn parse_hidden_inputs_for_select_form(html: &str, select_name: &str) -> HashMap<String, String> {
    let doc = Html::parse_document(html);
    let mut hidden = HashMap::new();
    for form in doc.select(&sel("form")) {
        if form.select(&sel(&format!("select[name='{select_name}']"))).next().is_none() {
            continue;
        }
        for inp in form.select(&sel("input[type='hidden']")) {
            if let Some(name) = inp.value().attr("name") {
                let val = inp.value().attr("value").unwrap_or("").to_string();
                hidden.insert(name.to_string(), val);
            }
        }
        break;
    }
    hidden
}

pub struct SubjectMeta {
    pub code: String,
    pub name: String,
    pub subject_type: String,
    pub teacher: String,
}

/// Parses `/ktuacademics/student/subject` while guarding against Etlab's nested `<tr>` HTML quirk.
pub fn parse_subject_metadata(html: &str) -> HashMap<String, SubjectMeta> {
    let doc = Html::parse_document(html);
    let mut map = HashMap::new();
    let mut seen_codes = HashSet::new();

    for row in doc.select(&sel("table.section tr")) {
        // Direct child cells only to avoid double-reading nested <tr>s
        let tds: Vec<ElementRef<'_>> = row
            .children()
            .filter_map(ElementRef::wrap)
            .filter(|el| el.value().name() == "td")
            .collect();

        if tds.len() < 4 {
            continue;
        }

        let subj_raw = clean_ws(&tds[1].text().collect::<String>());
        let subj_type = clean_ws(&tds[2].text().collect::<String>());
        let teacher = clean_ws(&tds[3].text().collect::<String>());

        if let Some(caps) = code_name_re().captures(&subj_raw) {
            let code = caps[1].trim().to_string();
            let name = caps[2].trim().to_string();
            if seen_codes.insert(code.clone()) {
                map.insert(
                    code.clone(),
                    SubjectMeta {
                        code,
                        name,
                        subject_type: subj_type,
                        teacher,
                    },
                );
            }
        }
    }

    map
}

pub struct DutyLeaveAttendanceParse {
    pub student_name_fallback: Option<String>,
    pub subjects: Vec<SubjectAttendance>,
    pub overall_attended: u32,
    pub overall_total: u32,
    pub overall_percentage: f64,
    pub duty_leave_count: u32,
}

pub fn parse_dutyleave_attendance(
    html: &str,
    meta_map: &HashMap<String, SubjectMeta>,
) -> Result<DutyLeaveAttendanceParse, AppError> {
    let doc = Html::parse_document(html);
    let table = doc
        .select(&sel("table.items"))
        .next()
        .ok_or_else(|| AppError::Parse("Attendance summary table not found".into()))?;

    let rows: Vec<ElementRef<'_>> = table.select(&sel("tr")).collect();
    if rows.len() < 2 {
        return Err(AppError::Parse("Attendance summary table has no data row".into()));
    }

    let headers: Vec<String> = rows[0]
        .select(&sel("th, td"))
        .map(|c| clean_ws(&c.text().collect::<String>()))
        .collect();
    let values: Vec<String> = rows[1]
        .select(&sel("td, th"))
        .map(|c| clean_ws(&c.text().collect::<String>()))
        .collect();

    if headers.len() != values.len() {
        return Err(AppError::Parse(format!(
            "Header/value column mismatch ({} vs {})",
            headers.len(),
            values.len()
        )));
    }

    let mut student_name_fallback = None;
    let mut duty_leave_count = 0u32;
    let mut overall_attended = 0u32;
    let mut overall_total = 0u32;
    let mut subjects = Vec::new();

    for (hdr, val) in headers.iter().zip(values.iter()) {
        let low = hdr.to_lowercase();
        if low == "uni reg no" || low == "roll no" || low == "percentage" || low == "duty leave percentage" {
            continue;
        }
        if low == "name" {
            if !val.is_empty() {
                student_name_fallback = Some(val.clone());
            }
            continue;
        }
        if low == "duty leave" {
            duty_leave_count = val.parse::<u32>().unwrap_or(0);
            continue;
        }
        if low == "total" {
            if let Some(caps) = fraction_re().captures(val) {
                overall_attended = caps[1].parse().unwrap_or(0);
                overall_total = caps[2].parse().unwrap_or(0);
            }
            continue;
        }

        // Subject column (header is subject code like "24SJGAMAT301")
        let (attended, total) = if let Some(caps) = fraction_re().captures(val) {
            (
                caps[1].parse::<u32>().unwrap_or(0),
                caps[2].parse::<u32>().unwrap_or(0),
            )
        } else {
            (0, 0)
        };

        let percentage = if total > 0 {
            (attended as f64 / total as f64) * 100.0
        } else {
            0.0
        };

        let meta = meta_map.get(hdr);
        subjects.push(SubjectAttendance {
            code: hdr.clone(),
            name: meta.map(|m| m.name.clone()).unwrap_or_else(|| hdr.clone()),
            subject_type: meta
                .map(|m| m.subject_type.clone())
                .unwrap_or_else(|| "Theory".into()),
            teacher: meta.map(|m| m.teacher.clone()).unwrap_or_default(),
            attended,
            total,
            percentage,
        });
    }

    // Fallback sum if Total column wasn't parsed
    if overall_total == 0 && !subjects.is_empty() {
        overall_attended = subjects
            .iter()
            .fold(0u32, |acc, s| acc.saturating_add(s.attended));
        overall_total = subjects
            .iter()
            .fold(0u32, |acc, s| acc.saturating_add(s.total));
    }

    let overall_percentage = if overall_total > 0 {
        (overall_attended as f64 / overall_total as f64) * 100.0
    } else {
        0.0
    };

    Ok(DutyLeaveAttendanceParse {
        student_name_fallback,
        subjects,
        overall_attended,
        overall_total,
        overall_percentage,
        duty_leave_count,
    })
}

pub fn parse_timetable(html: &str) -> Result<(Vec<String>, Vec<TimetableDay>), AppError> {
    let doc = Html::parse_document(html);
    let table = doc
        .select(&sel("table.items"))
        .next()
        .ok_or_else(|| AppError::Parse("Timetable table not found".into()))?;

    let rows: Vec<ElementRef<'_>> = table.select(&sel("tr")).collect();
    if rows.is_empty() {
        return Err(AppError::Parse("Timetable table is empty".into()));
    }

    let header_cells: Vec<String> = rows[0]
        .select(&sel("th, td"))
        .map(el_text)
        .collect();

    // Only keep Periods 1..=7 (9:00 AM to 4:30 PM); ignore remedial hours Period 8+
    let mut period_headers: Vec<(usize, u8, String)> = Vec::new();
    for (idx, h) in header_cells.iter().enumerate().skip(1) {
        let p_num = day_num_re()
            .captures(h)
            .and_then(|c| c[1].parse::<u8>().ok())
            .unwrap_or_else(|| u8::try_from(idx).unwrap_or(u8::MAX));
        if p_num > 7 {
            continue;
        }
        let time_range = if let (Some(start), Some(end)) = (h.find('['), h.find(']')) {
            if start < end {
                clean_ws(&h[start + 1..end])
            } else {
                format!("Period {p_num}")
            }
        } else {
            format!("Period {p_num}")
        };
        period_headers.push((idx, p_num, time_range));
    }

    let period_labels = period_headers
        .iter()
        .map(|(_, p, t)| format!("P{p} ({t})"))
        .collect();

    let mut days = Vec::new();
    for row in rows.iter().skip(1) {
        let cells: Vec<ElementRef<'_>> = row.select(&sel("td, th")).collect();
        if cells.is_empty() {
            continue;
        }

        let day_raw = el_text(cells[0]);
        let day_low = day_raw.to_lowercase();
        let weekday = if day_low.starts_with("monday") {
            "Monday"
        } else if day_low.starts_with("tuesday") {
            "Tuesday"
        } else if day_low.starts_with("wednesday") {
            "Wednesday"
        } else if day_low.starts_with("thursday") {
            "Thursday"
        } else if day_low.starts_with("friday") {
            "Friday"
        } else {
            continue;
        };

        let mut slots = Vec::new();
        for &(col_idx, p_num, ref time_range) in &period_headers {
            let Some(cell) = cells.get(col_idx) else {
                continue;
            };
            let raw_text = el_text(*cell);
            let classes: Vec<&str> = cell.value().classes().collect();
            let low = raw_text.to_lowercase();

            let kind = if classes.contains(&"FP") || low == "free period" || raw_text.is_empty() {
                SlotKind::Free
            } else if low.contains("elective") || classes.contains(&"EL") {
                SlotKind::Elective
            } else if classes.contains(&"PR") {
                SlotKind::Practical
            } else if classes.contains(&"TA") {
                SlotKind::Ta
            } else {
                SlotKind::Theory
            };

            let (subject_code, subject_name) = if kind == SlotKind::Free {
                (None, None)
            } else if let Some(caps) = code_name_re().captures(&raw_text) {
                let code = caps[1].trim().to_string();
                let cleaned_name = clean_ws(&bracket_tag_re().replace(&caps[2], ""));
                (Some(code), Some(cleaned_name))
            } else {
                let cleaned_name = clean_ws(&bracket_tag_re().replace(&raw_text, ""));
                (None, Some(cleaned_name))
            };

            slots.push(TimetableSlot {
                period: p_num,
                time_range: time_range.clone(),
                raw_text,
                kind,
                subject_code,
                subject_name,
            });
        }

        days.push(TimetableDay {
            day: weekday.to_string(),
            slots,
        });
    }

    Ok((period_labels, days))
}

pub fn parse_calendar_grid(
    html: &str,
    semester: String,
    month: u8,
    year: u16,
    fallback_periods: &[String],
    subject_names: &HashMap<String, String>,
) -> Result<CalendarGrid, AppError> {
    let doc = Html::parse_document(html);
    let table = doc
        .select(&sel("table#itsthetable"))
        .next()
        .ok_or_else(|| AppError::Parse("Monthly calendar table (#itsthetable) not found".into()))?;

    let rows: Vec<ElementRef<'_>> = table.select(&sel("tr")).collect();
    if rows.is_empty() {
        return Err(AppError::Parse("Calendar table is empty".into()));
    }

    let mut days = Vec::new();

    for row in rows.iter().skip(1) {
        let cells: Vec<ElementRef<'_>> = row.select(&sel("th, td")).collect();
        if cells.is_empty() {
            continue;
        }

        // Skip footer percentage row (e.g. colspan=12 "% For the month...")
        if cells[0].value().attr("colspan").is_some() {
            continue;
        }

        let label = clean_ws(&cells[0].text().collect::<String>());
        let Some(day_num) = day_num_re()
            .captures(&label)
            .and_then(|c| c[1].parse::<u8>().ok())
        else {
            continue;
        };

        let is_sunday = cells[0].value().classes().any(|c| c == "sun-day");

        // Holiday row has <td colspan="11" class="holiday">
        let is_holiday = cells
            .get(1)
            .map(|c| {
                c.value().classes().any(|cl| cl == "holiday")
                    || c.value().attr("colspan").is_some()
            })
            .unwrap_or(false);

        let mut day_cells = Vec::new();
        if !is_holiday {
            for p_idx in 1..=7u8 {
                let Some(cell) = cells.get(p_idx as usize) else {
                    break;
                };
                let classes: Vec<&str> = cell.value().classes().collect();
                let status = if classes.contains(&"present") {
                    CellStatus::Present
                } else if classes.contains(&"absent") {
                    CellStatus::Absent
                } else if classes.contains(&"dutyleave") {
                    CellStatus::DutyLeave
                } else if classes.contains(&"leave") {
                    CellStatus::Leave
                } else if classes.contains(&"onduty") {
                    CellStatus::OnDuty
                } else if classes.contains(&"suspension") {
                    CellStatus::Suspension
                } else if classes.contains(&"special") {
                    CellStatus::Special
                } else if classes.contains(&"holiday") {
                    CellStatus::Holiday
                } else {
                    CellStatus::Empty
                };

                let raw_text = el_text(*cell);
                let (subject_code, subject_name) = if raw_text.is_empty() {
                    (None, None)
                } else if let Some(caps) = code_name_re().captures(&raw_text) {
                    let code = caps[1].trim().to_string();
                    let name = subject_names
                        .get(&code)
                        .cloned()
                        .unwrap_or_else(|| caps[2].trim().to_string());
                    (Some(code), Some(name))
                } else {
                    (None, Some(raw_text.clone()))
                };

                day_cells.push(CalendarCell {
                    period: p_idx,
                    status,
                    raw_text,
                    subject_code,
                    subject_name,
                });
            }
        }

        days.push(CalendarDay {
            day: day_num,
            label,
            is_sunday,
            is_holiday,
            cells: day_cells,
        });
    }

    let periods = if fallback_periods.len() == 7 {
        fallback_periods.to_vec()
    } else {
        (1..=7).map(|p| format!("P{p}")).collect()
    };

    Ok(CalendarGrid {
        semester,
        month,
        year,
        periods,
        days,
    })
}
