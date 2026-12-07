use std::collections::HashMap;
use std::io::Read;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use tokio::sync::Mutex;
use url::Url;
use wreq::{redirect::Policy, Client};
use wreq_util::Emulation;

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
const SESSION_TTL: Duration = Duration::from_secs(15 * 60);
const MAX_CACHED_SESSIONS: usize = 64;

#[derive(Clone)]
pub struct CachedSession {
    pub username: String,
    pub client: Client,
    pub dl_url: Option<String>,
    pub expires_at: Instant,
}

pub type SharedSessionCache = Arc<Mutex<HashMap<String, CachedSession>>>;

pub fn new_session_cache() -> SharedSessionCache {
    Arc::new(Mutex::new(HashMap::new()))
}

fn generate_session_token() -> String {
    let mut bytes = [0u8; 24];
    if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
        if f.read_exact(&mut bytes).is_ok() {
            return bytes.iter().map(|b| format!("{b:02x}")).collect();
        }
    }
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{nanos:032x}")
}

async fn get_cached_session(
    cache: &SharedSessionCache,
    token: Option<&str>,
    username: &str,
) -> Option<CachedSession> {
    let tok = token?.trim();
    if tok.is_empty() {
        return None;
    }
    let now = Instant::now();
    let mut guard = cache.lock().await;
    guard.retain(|_, v| v.expires_at > now);
    guard.get(tok).and_then(|s| {
        if s.username.eq_ignore_ascii_case(username.trim()) {
            Some(s.clone())
        } else {
            None
        }
    })
}

async fn store_cached_session(
    cache: &SharedSessionCache,
    existing_token: Option<&str>,
    username: String,
    client: Client,
    dl_url: Option<String>,
) -> String {
    let now = Instant::now();
    let mut guard = cache.lock().await;
    guard.retain(|_, v| v.expires_at > now);

    if guard.len() >= MAX_CACHED_SESSIONS {
        if let Some(oldest_key) = guard
            .iter()
            .min_by_key(|(_, v)| v.expires_at)
            .map(|(k, _)| k.clone())
        {
            guard.remove(&oldest_key);
        }
    }

    let token = existing_token
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .unwrap_or_else(generate_session_token);

    guard.insert(
        token.clone(),
        CachedSession {
            username,
            client,
            dl_url,
            expires_at: now + SESSION_TTL,
        },
    );
    token
}

async fn remove_cached_session(cache: &SharedSessionCache, token: Option<&str>) {
    if let Some(tok) = token.map(str::trim).filter(|t| !t.is_empty()) {
        let mut guard = cache.lock().await;
        guard.remove(tok);
    }
}

fn build_client() -> Result<Client, AppError> {
    Client::builder()
        .emulation(Emulation::Chrome131)
        .redirect(Policy::none())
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

async fn read_limited_text(resp: wreq::Response) -> Result<String, AppError> {
    if let Some(len) = resp.content_length() {
        if len > MAX_UPSTREAM_BODY_BYTES as u64 {
            return Err(AppError::Upstream(
                "Etlab response exceeded maximum allowed size".into(),
            ));
        }
    }

    let bytes = resp.bytes().await?;
    if bytes.len() > MAX_UPSTREAM_BODY_BYTES {
        return Err(AppError::Upstream(
            "Etlab response exceeded maximum allowed size".into(),
        ));
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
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

fn is_login_redirect_url(url_str: &str) -> bool {
    Url::parse(url_str)
        .map(|u| u.path().contains("/user/login"))
        .unwrap_or(false)
}

/// Logs into Etlab and stops immediately once the 302 redirect leaves `/user/login`
/// (skips rendering the heavy `/` student dashboard page).
async fn login(client: &Client, username: &str, password: &str) -> Result<(), AppError> {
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

    let resp = client
        .post(LOGIN_URL)
        .header("Referer", LOGIN_URL)
        .header("Origin", BASE_URL)
        .form(&payload)
        .send()
        .await?;

    let post_status = resp.status();
    if post_status.is_redirection() {
        let loc = resp
            .headers()
            .get("location")
            .and_then(|v| v.to_str().ok())
            .ok_or_else(|| {
                AppError::Upstream("Etlab login redirect missing Location header".into())
            })?;
        let next_url = resolve_url(LOGIN_URL, loc)?;
        let next_path = Url::parse(&next_url)
            .map(|u| u.path().to_string())
            .unwrap_or_else(|_| "<unparsed>".into());
        tracing::info!(status = %post_status, redirect_path = %next_path, "Etlab login POST redirected");
        if next_path.contains("/user/login") {
            return Err(AppError::Auth("Check your Etlab username/password".into()));
        }
        return Ok(());
    }

    let body = read_limited_text(resp).await?;
    tracing::info!(status = %post_status, "Etlab login POST stayed on login page");

    if !post_status.is_success() || body.contains("Just a moment...") {
        return Err(AppError::Upstream(format!(
            "Etlab login blocked or returned HTTP {post_status}"
        )));
    }

    let msg = parser::parse_login_error(&body)
        .unwrap_or_else(|| "Check your Etlab username/password".into());
    Err(AppError::Auth(msg))
}

fn pick_selected_or_last(options: &[SelectOption]) -> Option<String> {
    options
        .iter()
        .find(|o| o.selected)
        .or_else(|| options.last())
        .map(|o| o.value.clone())
}

pub async fn sync_student_data(
    cache: &SharedSessionCache,
    req: SyncRequest,
) -> Result<SyncResponse, AppError> {
    let cached = get_cached_session(cache, req.session_token.as_deref(), &req.username).await;
    let used_cached = cached.is_some();

    let (client, cached_dl_url) = match cached {
        Some(s) => (s.client, s.dl_url),
        None => {
            let c = build_client()?;
            login(&c, &req.username, &req.password).await?;
            (c, None)
        }
    };

    match run_sync_with_client(&client, cached_dl_url.as_deref(), &req).await {
        Ok((mut res, discovered_dl_url)) => {
            let tok = store_cached_session(
                cache,
                if used_cached {
                    req.session_token.as_deref()
                } else {
                    None
                },
                req.username.trim().to_string(),
                client,
                discovered_dl_url,
            )
            .await;
            res.session_token = Some(tok);
            Ok(res)
        }
        Err(AppError::Auth(_)) if used_cached => {
            // Etlab session expired on server side: transparently re-login once
            remove_cached_session(cache, req.session_token.as_deref()).await;
            let fresh_client = build_client()?;
            login(&fresh_client, &req.username, &req.password).await?;
            let (mut res, discovered_dl_url) =
                run_sync_with_client(&fresh_client, None, &req).await?;
            let tok = store_cached_session(
                cache,
                None,
                req.username.trim().to_string(),
                fresh_client,
                discovered_dl_url,
            )
            .await;
            res.session_token = Some(tok);
            Ok(res)
        }
        Err(e) => Err(e),
    }
}

async fn run_sync_with_client(
    client: &Client,
    cached_dl_url: Option<&str>,
    req: &SyncRequest,
) -> Result<(SyncResponse, Option<String>), AppError> {
    let quick = req.quick.unwrap_or(false);

    // Always fetch attendance landing (gives semester/month/year options + dl_url + student name)
    let (att_url, _, _, att_html) =
        send_pinned(client, ATTENDANCE_URL, RequestMethod::Get, None).await?;
    if is_login_redirect_url(&att_url) {
        return Err(AppError::Auth("Etlab session expired".into()));
    }

    let mut student_name = parser::parse_student_name(&att_html);
    let semesters = parser::parse_select_options(&att_html, "semester");
    let available_months = parser::parse_select_options(&att_html, "month");
    let available_years = parser::parse_select_options(&att_html, "year");

    let active_semester = req
        .semester
        .clone()
        .or_else(|| pick_selected_or_last(&semesters))
        .unwrap_or_else(|| "1".into());

    let dl_url = match cached_dl_url {
        Some(u) => u.to_string(),
        None => {
            let dl_href = parser::find_attendance_dutyleave_href(&att_html)?;
            resolve_url(ATTENDANCE_URL, &dl_href)?
        }
    };

    // Fetch Attendance By Subject WITH Duty Leave (strictly never without duty leave)
    let (dl_final_url, _, _, dl_initial_html) =
        send_pinned(client, &dl_url, RequestMethod::Get, None).await?;
    if is_login_redirect_url(&dl_final_url) {
        return Err(AppError::Auth("Etlab session expired".into()));
    }

    let dl_semesters = parser::parse_select_options(&dl_initial_html, "semester");
    let current_dl_sem = pick_selected_or_last(&dl_semesters);
    let dl_html = if req.semester.is_some() && current_dl_sem.as_deref() != Some(&active_semester) {
        let mut form = parser::parse_hidden_inputs_for_select_form(&dl_initial_html, "semester");
        form.insert("semester".into(), active_semester.clone());
        let (_, _, _, html) =
            send_pinned(client, &dl_url, RequestMethod::PostForm(form), Some(&dl_url)).await?;
        html
    } else {
        dl_initial_html
    };

    // In quick mode, skip timetable and subject catalog pages
    let (meta_map, period_labels, mut timetable) = if quick {
        (HashMap::new(), Vec::new(), Vec::new())
    } else {
        let (_, _, _, tt_html) =
            send_pinned(client, TIMETABLE_URL, RequestMethod::Get, None).await?;
        let (_, _, _, subj_html) =
            send_pinned(client, SUBJECTS_URL, RequestMethod::Get, None).await?;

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
                    send_pinned(client, subj_url.as_str(), RequestMethod::Get, None).await?;
                html
            } else {
                subj_html
            }
        } else {
            subj_html
        };

        let meta_map = parser::parse_subject_metadata(&subj_meta_html);
        let (period_labels, timetable) = parser::parse_timetable(&tt_html)?;
        (meta_map, period_labels, timetable)
    };

    let dl_parsed = parser::parse_dutyleave_attendance(&dl_html, &meta_map)?;
    if student_name.is_none() {
        student_name = dl_parsed.student_name_fallback;
    }

    let mut subjects = dl_parsed.subjects;
    if !timetable.is_empty() {
        matcher::resolve_timetable_and_sort_subjects(&mut subjects, &mut timetable);
    }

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
            client,
            ATTENDANCE_URL,
            RequestMethod::PostForm(form),
            Some(ATTENDANCE_URL),
        )
        .await?;
        (posted, m_num, y_num)
    } else {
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
                client,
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
        quick = quick,
        subjects = subjects.len(),
        timetable_days = timetable.len(),
        cal_month = calendar.month,
        cal_year = calendar.year,
        "Etlab sync parsed"
    );

    Ok((
        SyncResponse {
            session_token: None,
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
        },
        Some(dl_url),
    ))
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

pub async fn fetch_calendar_month(
    cache: &SharedSessionCache,
    req: CalendarRequest,
) -> Result<CalendarGrid, AppError> {
    let m_num = parse_valid_month(&req.month)?;
    let y_num = parse_valid_year(&req.year)?;

    let cached = get_cached_session(cache, req.session_token.as_deref(), &req.username).await;
    let used_cached = cached.is_some();

    let client = match cached {
        Some(s) => s.client,
        None => {
            let c = build_client()?;
            login(&c, &req.username, &req.password).await?;
            c
        }
    };

    match run_calendar_with_client(&client, &req, m_num, y_num).await {
        Ok(grid) => {
            let dl_url = cached.as_ref().and_then(|s| s.dl_url.clone());
            store_cached_session(
                cache,
                if used_cached {
                    req.session_token.as_deref()
                } else {
                    None
                },
                req.username.trim().to_string(),
                client,
                dl_url,
            )
            .await;
            Ok(grid)
        }
        Err(AppError::Auth(_)) if used_cached => {
            remove_cached_session(cache, req.session_token.as_deref()).await;
            let fresh_client = build_client()?;
            login(&fresh_client, &req.username, &req.password).await?;
            let grid = run_calendar_with_client(&fresh_client, &req, m_num, y_num).await?;
            store_cached_session(
                cache,
                None,
                req.username.trim().to_string(),
                fresh_client,
                None,
            )
            .await;
            Ok(grid)
        }
        Err(e) => Err(e),
    }
}

async fn run_calendar_with_client(
    client: &Client,
    req: &CalendarRequest,
    m_num: u8,
    y_num: u16,
) -> Result<CalendarGrid, AppError> {
    let (att_url, _, _, att_html) =
        send_pinned(client, ATTENDANCE_URL, RequestMethod::Get, None).await?;
    if is_login_redirect_url(&att_url) {
        return Err(AppError::Auth("Etlab session expired".into()));
    }

    let mut form = parser::parse_hidden_inputs_for_select_form(&att_html, "month");
    form.insert("semester".into(), req.semester.clone());
    form.insert("month".into(), req.month.clone());
    form.insert("year".into(), req.year.clone());

    let (cal_url, _, _, cal_html) = send_pinned(
        client,
        ATTENDANCE_URL,
        RequestMethod::PostForm(form),
        Some(ATTENDANCE_URL),
    )
    .await?;
    if is_login_redirect_url(&cal_url) {
        return Err(AppError::Auth("Etlab session expired".into()));
    }

    let empty_names = HashMap::new();
    parser::parse_calendar_grid(&cal_html, req.semester.clone(), m_num, y_num, &[], &empty_names)
}
