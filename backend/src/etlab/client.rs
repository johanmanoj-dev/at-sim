use std::collections::HashMap;
use std::time::Duration;

use wreq::{redirect::Policy, Client};
use wreq_util::Emulation;
use url::Url;

use crate::error::AppError;
use crate::etlab::{matcher, parser};
use crate::models::{CalendarGrid, CalendarRequest, SelectOption, SyncRequest, SyncResponse};

const ALLOWED_HOST: &str = "sjcetpalai.etlab.in";
const BASE_URL: &str = "https://sjcetpalai.etlab.in";
const LOGIN_URL: &str = "https://sjcetpalai.etlab.in/user/login";
const ATTENDANCE_URL: &str = "https://sjcetpalai.etlab.in/ktuacademics/student/attendance";
const TIMETABLE_URL: &str = "https://sjcetpalai.etlab.in/student/timetable";
const SUBJECTS_URL: &str = "https://sjcetpalai.etlab.in/ktuacademics/student/subject";
const MAX_UPSTREAM_BODY_BYTES: usize = 5 * 1024 * 1024;
const MAX_REDIRECTS: usize = 10;

fn build_client() -> Result<Client, AppError> {
    Client::builder()
        .emulation(Emulation::Chrome131)
        .redirect(Policy::limited(0))
        .cookie_store(true)
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| {
            tracing::error!(error = %e, "Failed to build HTTP client");
            AppError::Upstream("Failed to initialize Etlab client".into())
        })
}

fn validate_pinned_url(url: &Url) -> Result<(), AppError> {
    if url.scheme() != "https"
        || url.host_str() != Some(ALLOWED_HOST)
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(AppError::Upstream(
            "Blocked disallowed Etlab URL or redirect target".into(),
        ));
    }
    Ok(())
}

fn resolve_url(base: &str, href: &str) -> Result<String, AppError> {
    let base_url = Url::parse(base).map_err(|e| AppError::Parse(e.to_string()))?;
    let joined = base_url
        .join(href)
        .map_err(|e| AppError::Parse(e.to_string()))?;
    validate_pinned_url(&joined)?;
    Ok(joined.to_string())
}

async fn read_limited_text(mut resp: wreq::Response) -> Result<String, AppError> {
    if let Some(len) = resp.content_length() {
        if len > MAX_UPSTREAM_BODY_BYTES as u64 {
            return Err(AppError::Upstream(
                "Etlab response exceeded maximum allowed size".into(),
            ));
        }
    }

    let mut buf = Vec::new();
    while let Some(chunk) = resp.chunk().await? {
        if buf.len().saturating_add(chunk.len()) > MAX_UPSTREAM_BODY_BYTES {
            return Err(AppError::Upstream(
                "Etlab response exceeded maximum allowed size".into(),
            ));
        }
        buf.extend_from_slice(&chunk);
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

enum RequestMethod {
    Get,
    PostForm(HashMap<String, String>),
}

async fn send_pinned(
    client: &Client,
    initial_url: &str,
    mut method: RequestMethod,
    referer: Option<&str>,
) -> Result<(String, u16, bool, String), AppError> {
    let mut current_url = resolve_url(BASE_URL, initial_url)?;
    let mut current_referer = referer.map(str::to_string);

    for _ in 0..=MAX_REDIRECTS {
        let parsed = Url::parse(&current_url).map_err(|e| AppError::Parse(e.to_string()))?;
        validate_pinned_url(&parsed)?;

        let resp = match &method {
            RequestMethod::Get => client.get(&current_url).send().await?,
            RequestMethod::PostForm(form) => {
                let mut req = client
                    .post(&current_url)
                    .header("Origin", BASE_URL)
                    .form(form);
                if let Some(ref ref_url) = current_referer {
                    req = req.header("Referer", ref_url);
                }
                req.send().await?
            }
        };

        let status = resp.status();
        if status.is_redirection() {
            let loc = resp
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .ok_or_else(|| {
                    AppError::Upstream("Etlab returned redirect without Location header".into())
                })?;
            let next_url = resolve_url(&current_url, loc)?;
            let code = status.as_u16();
            if code != 307 && code != 308 {
                method = RequestMethod::Get;
            }
            current_referer = Some(current_url);
            current_url = next_url;
            continue;
        }

        let is_success = status.is_success();
        let status_code = status.as_u16();
        let body = read_limited_text(resp).await?;
        return Ok((current_url, status_code, is_success, body));
    }

    Err(AppError::Upstream("Too many Etlab redirects".into()))
}

async fn login(client: &Client, username: &str, password: &str) -> Result<String, AppError> {
    if username.trim().is_empty() || password.is_empty() {
        return Err(AppError::BadRequest(
            "Username and password are required".into(),
        ));
    }

    let (_, status, is_success, login_html) =
        send_pinned(client, LOGIN_URL, RequestMethod::Get, None).await?;
    if !is_success {
        return Err(AppError::Upstream(format!(
            "Etlab login page returned HTTP {status}"
        )));
    }

    let mut payload = parser::parse_hidden_inputs(&login_html);
    payload.insert("LoginForm[username]".into(), username.trim().to_string());
    payload.insert("LoginForm[password]".into(), password.to_string());

    let (final_url, post_status, post_ok, body) = send_pinned(
        client,
        LOGIN_URL,
        RequestMethod::PostForm(payload),
        Some(LOGIN_URL),
    )
    .await?;

    let final_path = Url::parse(&final_url)
        .map(|u| u.path().to_string())
        .unwrap_or_else(|_| "<unparsed>".into());
    tracing::info!(status = %post_status, final_path = %final_path, "Etlab login POST completed");

    if !post_ok || body.contains("Just a moment...") {
        return Err(AppError::Upstream(format!(
            "Etlab login blocked or returned HTTP {post_status}"
        )));
    }

    if final_path.contains("/user/login") {
        let msg = parser::parse_login_error(&body)
            .unwrap_or_else(|| "Check your Etlab username/password".into());
        return Err(AppError::Auth(msg));
    }

    Ok(body)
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
        let (_, _, _, html) = send_pinned(&client, ATTENDANCE_URL, RequestMethod::Get, None).await?;
        Ok::<_, AppError>(html)
    };
    let tt_fut = async {
        let (_, _, _, html) = send_pinned(&client, TIMETABLE_URL, RequestMethod::Get, None).await?;
        Ok::<_, AppError>(html)
    };
    let subj_fut = async {
        let (_, _, _, html) = send_pinned(&client, SUBJECTS_URL, RequestMethod::Get, None).await?;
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
    let (_, _, _, dl_initial_html) = send_pinned(&client, &dl_url, RequestMethod::Get, None).await?;

    let dl_semesters = parser::parse_select_options(&dl_initial_html, "semester");
    let current_dl_sem = pick_selected_or_last(&dl_semesters);
    let dl_html = if req.semester.is_some() && current_dl_sem.as_deref() != Some(&active_semester) {
        let mut form = parser::parse_hidden_inputs_for_select_form(&dl_initial_html, "semester");
        form.insert("semester".into(), active_semester.clone());
        let (_, _, _, html) = send_pinned(
            &client,
            &dl_url,
            RequestMethod::PostForm(form),
            Some(&dl_url),
        )
        .await?;
        html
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
            let mut subj_url =
                Url::parse(SUBJECTS_URL).map_err(|e| AppError::Parse(e.to_string()))?;
            subj_url.query_pairs_mut().append_pair("sem_id", &sid);
            let (_, _, _, html) =
                send_pinned(&client, subj_url.as_str(), RequestMethod::Get, None).await?;
            html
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
        let m_num = parse_valid_month(&m)?;
        let y_num = parse_valid_year(&req_year)?;
        let mut form = parser::parse_hidden_inputs_for_select_form(&att_html, "month");
        form.insert("semester".into(), active_semester.clone());
        form.insert("month".into(), m);
        form.insert("year".into(), req_year);
        let (_, _, _, posted) = send_pinned(
            &client,
            ATTENDANCE_URL,
            RequestMethod::PostForm(form),
            Some(ATTENDANCE_URL),
        )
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
            let (_, _, _, posted) = send_pinned(
                &client,
                ATTENDANCE_URL,
                RequestMethod::PostForm(form),
                Some(ATTENDANCE_URL),
            )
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

fn parse_valid_month(raw: &str) -> Result<u8, AppError> {
    let m = raw
        .trim()
        .parse::<u8>()
        .map_err(|_| AppError::BadRequest("Invalid month".into()))?;
    if !(1..=12).contains(&m) {
        return Err(AppError::BadRequest("Month must be between 1 and 12".into()));
    }
    Ok(m)
}

fn parse_valid_year(raw: &str) -> Result<u16, AppError> {
    let y = raw
        .trim()
        .parse::<u16>()
        .map_err(|_| AppError::BadRequest("Invalid year".into()))?;
    if !(2000..=2100).contains(&y) {
        return Err(AppError::BadRequest("Year out of supported range".into()));
    }
    Ok(y)
}

pub async fn fetch_calendar_month(req: CalendarRequest) -> Result<CalendarGrid, AppError> {
    let m_num = parse_valid_month(&req.month)?;
    let y_num = parse_valid_year(&req.year)?;

    let client = build_client()?;
    login(&client, &req.username, &req.password).await?;

    let (_, _, _, att_html) = send_pinned(&client, ATTENDANCE_URL, RequestMethod::Get, None).await?;
    let mut form = parser::parse_hidden_inputs_for_select_form(&att_html, "month");
    form.insert("semester".into(), req.semester.clone());
    form.insert("month".into(), req.month.clone());
    form.insert("year".into(), req.year.clone());

    let (_, _, _, cal_html) = send_pinned(
        &client,
        ATTENDANCE_URL,
        RequestMethod::PostForm(form),
        Some(ATTENDANCE_URL),
    )
    .await?;

    let empty_names = HashMap::new();

    parser::parse_calendar_grid(&cal_html, req.semester, m_num, y_num, &[], &empty_names)
}
