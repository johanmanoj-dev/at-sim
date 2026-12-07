use std::collections::HashMap;
use std::time::Duration;

use wreq::{redirect::Policy, Client};
use wreq_util::Emulation;
use url::Url;

use crate::error::AppError;
use crate::etlab::{matcher, parser};
use crate::models::{CalendarGrid, CalendarRequest, SelectOption, SyncRequest, SyncResponse};

const BASE_URL: &str = "https://sjcetpalai.etlab.in";
const LOGIN_URL: &str = "https://sjcetpalai.etlab.in/user/login";
const ATTENDANCE_URL: &str = "https://sjcetpalai.etlab.in/ktuacademics/student/attendance";
const TIMETABLE_URL: &str = "https://sjcetpalai.etlab.in/student/timetable";
const SUBJECTS_URL: &str = "https://sjcetpalai.etlab.in/ktuacademics/student/subject";

fn build_client() -> Result<Client, AppError> {
    Client::builder()
        .emulation(Emulation::Chrome131)
        .redirect(Policy::limited(10))
        .cookie_store(true)
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| AppError::Upstream(format!("Failed to build HTTP client: {e}")))
}

async fn login(client: &Client, username: &str, password: &str) -> Result<String, AppError> {
    if username.trim().is_empty() || password.is_empty() {
        return Err(AppError::BadRequest(
            "Username and password are required".into(),
        ));
    }

    let login_page = client.get(LOGIN_URL).send().await?;
    let status = login_page.status();
    let login_html = login_page.text().await?;
    if !status.is_success() {
        return Err(AppError::Upstream(format!(
            "Etlab login page returned HTTP {status}"
        )));
    }

    let mut payload = parser::parse_hidden_inputs(&login_html);
    payload.insert("LoginForm[username]".into(), username.trim().to_string());
    payload.insert("LoginForm[password]".into(), password.to_string());

    let post_resp = client
        .post(LOGIN_URL)
        .header("Referer", LOGIN_URL)
        .header("Origin", BASE_URL)
        .form(&payload)
        .send()
        .await?;

    let post_status = post_resp.status();
    let final_url = post_resp.uri().to_string();
    let body = post_resp.text().await?;
    tracing::info!(status = %post_status, final_url = %final_url, "Etlab login POST completed");

    if !post_status.is_success() || body.contains("Just a moment...") {
        return Err(AppError::Upstream(format!(
            "Etlab login blocked or returned HTTP {post_status}"
        )));
    }

    if final_url.contains("/user/login") {
        let msg = parser::parse_login_error(&body)
            .unwrap_or_else(|| "Check your Etlab username/password".into());
        return Err(AppError::Auth(msg));
    }

    Ok(body)
}

fn resolve_url(base: &str, href: &str) -> Result<String, AppError> {
    let base_url = Url::parse(base).map_err(|e| AppError::Parse(e.to_string()))?;
    base_url
        .join(href)
        .map(|u| u.to_string())
        .map_err(|e| AppError::Parse(e.to_string()))
}

fn pick_selected_or_last(options: &[SelectOption]) -> Option<String> {
    options
        .iter()
        .find(|o| o.selected)
        .or_else(|| options.last())
        .map(|o| o.value.clone())
}

pub async fn sync_student_data(req: SyncRequest) -> Result<SyncResponse, AppError> {
    let client = build_client()?;
    let landing_html = login(&client, &req.username, &req.password).await?;
    let mut student_name = parser::parse_student_name(&landing_html);

    // Fetch attendance landing, timetable, and subject catalog concurrently
    let att_fut = async {
        let r = client.get(ATTENDANCE_URL).send().await?;
        let html = r.text().await?;
        Ok::<_, AppError>(html)
    };
    let tt_fut = async {
        let r = client.get(TIMETABLE_URL).send().await?;
        let html = r.text().await?;
        Ok::<_, AppError>(html)
    };
    let subj_fut = async {
        let r = client.get(SUBJECTS_URL).send().await?;
        let html = r.text().await?;
        Ok::<_, AppError>(html)
    };

    let (att_html, tt_html, subj_html) = tokio::try_join!(att_fut, tt_fut, subj_fut)?;

    let semesters = parser::parse_select_options(&att_html, "semester");
    let available_months = parser::parse_select_options(&att_html, "month");
    let available_years = parser::parse_select_options(&att_html, "year");

    let active_semester = req
        .semester
        .clone()
        .or_else(|| pick_selected_or_last(&semesters))
        .unwrap_or_else(|| "1".into());

    // Fetch Attendance By Subject WITH Duty Leave (strictly never without duty leave)
    let dl_href = parser::find_attendance_dutyleave_href(&att_html)?;
    let dl_url = resolve_url(ATTENDANCE_URL, &dl_href)?;
    let dl_initial_html = client.get(&dl_url).send().await?.text().await?;

    let dl_semesters = parser::parse_select_options(&dl_initial_html, "semester");
    let current_dl_sem = pick_selected_or_last(&dl_semesters);
    let dl_html = if req.semester.is_some() && current_dl_sem.as_deref() != Some(&active_semester) {
        let mut form = parser::parse_hidden_inputs_for_select_form(&dl_initial_html, "semester");
        form.insert("semester".into(), active_semester.clone());
        client
            .post(&dl_url)
            .header("Referer", &dl_url)
            .header("Origin", BASE_URL)
            .form(&form)
            .send()
            .await?
            .text()
            .await?
    } else {
        dl_initial_html
    };

    // If user requested a non-default semester, also fetch matching /ktuacademics/student/subject?sem_id=...
    let subj_meta_html = if req.semester.is_some() {
        let sem_label = semesters
            .iter()
            .find(|s| s.value == active_semester)
            .map(|s| s.label.clone());
        let sem_id_opts = parser::parse_select_options(&subj_html, "sem_id");
        let target_sem_id = sem_label.and_then(|lbl| {
            sem_id_opts
                .into_iter()
                .find(|o| o.label.eq_ignore_ascii_case(&lbl))
                .map(|o| o.value)
        });
        if let Some(sid) = target_sem_id {
            client
                .get(format!("{SUBJECTS_URL}?sem_id={sid}"))
                .send()
                .await?
                .text()
                .await?
        } else {
            subj_html
        }
    } else {
        subj_html
    };

    let meta_map = parser::parse_subject_metadata(&subj_meta_html);
    let dl_parsed = parser::parse_dutyleave_attendance(&dl_html, &meta_map)?;

    if student_name.is_none() {
        student_name = dl_parsed.student_name_fallback;
    }

    let (period_labels, mut timetable) = parser::parse_timetable(&tt_html)?;
    let mut subjects = dl_parsed.subjects;
    matcher::resolve_timetable_and_sort_subjects(&mut subjects, &mut timetable);

    let subject_name_map: HashMap<String, String> = subjects
        .iter()
        .map(|s| (s.code.clone(), s.name.clone()))
        .collect();

    // Determine which month/year calendar to return
    let default_year_val = pick_selected_or_last(&available_years).unwrap_or_else(|| "2026".into());
    let req_year = req.year.clone().unwrap_or_else(|| default_year_val.clone());
    let req_month = req.month.clone();

    let (cal_html, cal_month_num, cal_year_num) = if let Some(m) = req_month {
        let m_num = m.parse::<u8>().unwrap_or(1);
        let y_num = req_year.parse::<u16>().unwrap_or(2026);
        let mut form = parser::parse_hidden_inputs_for_select_form(&att_html, "month");
        form.insert("semester".into(), active_semester.clone());
        form.insert("month".into(), m);
        form.insert("year".into(), req_year);
        let posted = client
            .post(ATTENDANCE_URL)
            .header("Referer", ATTENDANCE_URL)
            .header("Origin", BASE_URL)
            .form(&form)
            .send()
            .await?
            .text()
            .await?;
        (posted, m_num, y_num)
    } else {
        // Use the most recent month available in Etlab if current calendar has no selected month
        let y_num = default_year_val.parse::<u16>().unwrap_or(2026);
        if let Some(sel_month) = available_months.iter().find(|o| o.selected) {
            let m_num = sel_month.value.parse::<u8>().unwrap_or(1);
            (att_html, m_num, y_num)
        } else if let Some(last_m) = available_months.last() {
            let m_num = last_m.value.parse::<u8>().unwrap_or(1);
            let mut form = parser::parse_hidden_inputs_for_select_form(&att_html, "month");
            form.insert("semester".into(), active_semester.clone());
            form.insert("month".into(), last_m.value.clone());
            form.insert("year".into(), default_year_val);
            let posted = client
                .post(ATTENDANCE_URL)
                .header("Referer", ATTENDANCE_URL)
                .header("Origin", BASE_URL)
                .form(&form)
                .send()
                .await?
                .text()
                .await?;
            (posted, m_num, y_num)
        } else {
            (att_html, 1, y_num)
        }
    };

    let calendar = parser::parse_calendar_grid(
        &cal_html,
        active_semester.clone(),
        cal_month_num,
        cal_year_num,
        &period_labels,
        &subject_name_map,
    )?;

    tracing::info!(
        subjects = subjects.len(),
        timetable_days = timetable.len(),
        timetable_mon_slots = timetable.first().map(|d| d.slots.len()).unwrap_or(0),
        cal_month = calendar.month,
        cal_year = calendar.year,
        cal_days = calendar.days.len(),
        "Etlab sync parsed"
    );

    Ok(SyncResponse {
        student_name: student_name.unwrap_or_else(|| "Student".into()),
        current_semester: active_semester,
        semesters,
        available_months,
        available_years,
        overall_attended: dl_parsed.overall_attended,
        overall_total: dl_parsed.overall_total,
        overall_percentage: dl_parsed.overall_percentage,
        duty_leave_count: dl_parsed.duty_leave_count,
        subjects,
        timetable,
        calendar,
    })
}

pub async fn fetch_calendar_month(req: CalendarRequest) -> Result<CalendarGrid, AppError> {
    let client = build_client()?;
    login(&client, &req.username, &req.password).await?;

    let att_html = client.get(ATTENDANCE_URL).send().await?.text().await?;
    let mut form = parser::parse_hidden_inputs_for_select_form(&att_html, "month");
    form.insert("semester".into(), req.semester.clone());
    form.insert("month".into(), req.month.clone());
    form.insert("year".into(), req.year.clone());

    let cal_html = client
        .post(ATTENDANCE_URL)
        .header("Referer", ATTENDANCE_URL)
        .header("Origin", BASE_URL)
        .form(&form)
        .send()
        .await?
        .text()
        .await?;

    let m_num = req.month.parse::<u8>().unwrap_or(1);
    let y_num = req.year.parse::<u16>().unwrap_or(2026);
    let empty_names = HashMap::new();

    parser::parse_calendar_grid(&cal_html, req.semester, m_num, y_num, &[], &empty_names)
}
