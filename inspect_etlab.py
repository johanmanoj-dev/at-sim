"""One-off read-only Etlab HTML structure inspector.

Logs into Etlab in-memory (no credentials stored) and dumps sanitized DOM/form/table
structure for:
  1. Post-login header/navbar (to locate student display name)
  2. /ktuacademics/student/attendance (all tab links)
  3. Attendance by Subject with Duty Leave (form + table headers + rows)
  4. Monthly Attendance Calendar / Day-wise view (form + CSS classes/styles + sample rows)
  5. /student/timetable (form + table headers + rows)

Output is written to etlab_structure_dump.txt in the current directory.
"""

from __future__ import annotations

import getpass
import os
import re
import sys
from pathlib import Path
from urllib.parse import urljoin

import requests
from bs4 import BeautifulSoup, Tag

BASE_URL = "https://sjcetpalai.etlab.in"
LOGIN_URL = f"{BASE_URL}/user/login"
ATTENDANCE_URL = f"{BASE_URL}/ktuacademics/student/attendance"
TIMETABLE_URL = f"{BASE_URL}/student/timetable"
OUTPUT_FILE = Path("etlab_structure_dump.txt")

HEADERS = {
    "User-Agent": (
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) "
        "AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
    ),
    "Accept": "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
    "Accept-Language": "en-US,en;q=0.9",
}


def clean_text(text: str) -> str:
    return " ".join(text.split())


def login(session: requests.Session, username: str, password: str) -> requests.Response:
    resp = session.get(LOGIN_URL, timeout=15)
    resp.raise_for_status()

    soup = BeautifulSoup(resp.text, "html.parser")
    payload: dict[str, str] = {}
    for inp in soup.find_all("input"):
        name = inp.get("name")
        if name and inp.get("type") == "hidden":
            payload[name] = inp.get("value", "")

    payload["LoginForm[username]"] = username
    payload["LoginForm[password]"] = password

    login_resp = session.post(
        LOGIN_URL,
        data=payload,
        headers={"Referer": LOGIN_URL, "Origin": BASE_URL},
        timeout=15,
        allow_redirects=True,
    )
    login_resp.raise_for_status()
    if "/user/login" in login_resp.url:
        raise RuntimeError("Login failed — check your username/password.")
    return login_resp


def tag_sig(tag: Tag) -> str:
    parts = [tag.name]
    if tag.get("id"):
        parts.append(f"#{tag['id']}")
    classes = tag.get("class")
    if classes:
        parts.append("." + ".".join(classes))
    return "".join(parts)


def dump_forms(soup: BeautifulSoup, page_url: str, out: list[str]) -> list[dict]:
    forms_info = []
    forms = soup.find_all("form")
    out.append(f"Forms found: {len(forms)}")
    for i, form in enumerate(forms, start=1):
        method = (form.get("method") or "get").upper()
        action = urljoin(page_url, form.get("action") or "")
        out.append(f"  [Form {i}] {method} {action} ({tag_sig(form)})")

        hidden: dict[str, str] = {}
        selects: dict[str, list[tuple[str, str, bool]]] = {}

        for inp in form.find_all("input"):
            name = inp.get("name")
            if not name:
                continue
            itype = inp.get("type", "text")
            if itype == "hidden":
                hidden[name] = inp.get("value", "")
            else:
                out.append(f"    input name={name!r} type={itype!r} value={inp.get('value', '')!r}")

        if hidden:
            out.append(f"    hidden inputs: {list(hidden.keys())}")

        for sel in form.find_all("select"):
            sel_name = sel.get("name") or sel.get("id") or "<unnamed>"
            opts = []
            for opt in sel.find_all("option"):
                val = opt.get("value", "")
                label = clean_text(opt.get_text(" ", strip=True))
                is_sel = opt.has_attr("selected")
                opts.append((val, label, is_sel))
            selects[sel_name] = opts
            out.append(f"    select name={sel_name!r} ({len(opts)} options):")
            for val, label, is_sel in opts:
                mark = " [SELECTED]" if is_sel else ""
                out.append(f"      - value={val!r} label={label!r}{mark}")

        forms_info.append(
            {"method": method, "action": action, "hidden": hidden, "selects": selects}
        )
    return forms_info


def dump_header_and_name_candidates(
    soup: BeautifulSoup, username: str, out: list[str]
) -> None:
    out.append("\n=== NAVBAR / HEADER / PROFILE CANDIDATES ===")
    header_roots = soup.select("header, nav, .navbar, .topbar, .user, .profile, #yw0, #user-menu")
    seen_texts: set[str] = set()
    for root in header_roots[:10]:
        out.append(f"Container: {tag_sig(root)}")
        for el in root.find_all(["a", "span", "li", "div", "strong", "b"], limit=40):
            txt = clean_text(el.get_text(" ", strip=True))
            if not txt or len(txt) > 80 or txt in seen_texts:
                continue
            seen_texts.add(txt)
            # Redact raw username/roll number if it appears
            safe_txt = txt.replace(username, "<USERNAME>")
            href = el.get("href", "")
            href_info = f" href={href!r}" if href else ""
            out.append(f"  {tag_sig(el)}{href_info} -> {safe_txt!r}")

    out.append("\nProfile/Dashboard links in page:")
    for a in soup.find_all("a", href=True):
        href = a["href"]
        txt = clean_text(a.get_text(" ", strip=True))
        if any(k in href.lower() or k in txt.lower() for k in ("profile", "user", "student", "logout", "welcome")):
            safe_txt = txt.replace(username, "<USERNAME>")
            out.append(f"  {tag_sig(a)} href={href!r} -> {safe_txt!r}")


def dump_tables(
    soup: BeautifulSoup,
    out: list[str],
    max_rows: int = 40,
    include_styles: bool = False,
) -> None:
    tables = soup.find_all("table")
    out.append(f"Tables found: {len(tables)}")
    for idx, table in enumerate(tables, start=1):
        rows = table.find_all("tr")
        out.append(f"\n  --- Table {idx} ({tag_sig(table)}, {len(rows)} rows) ---")
        for r_idx, row in enumerate(rows[:max_rows], start=1):
            row_attr = ""
            if include_styles:
                r_cls = ".".join(row.get("class") or [])
                r_sty = row.get("style", "")
                if r_cls or r_sty:
                    row_attr = f" [row class={r_cls!r} style={r_sty!r}]"

            cell_strs = []
            for cell in row.find_all(["th", "td"]):
                txt = clean_text(cell.get_text(" ", strip=True))
                extras = []
                if cell.name == "th":
                    extras.append("TH")
                if cell.get("colspan"):
                    extras.append(f"colspan={cell['colspan']}")
                if cell.get("rowspan"):
                    extras.append(f"rowspan={cell['rowspan']}")
                if include_styles:
                    cls = ".".join(cell.get("class") or [])
                    sty = cell.get("style", "")
                    if cls:
                        extras.append(f"cls={cls}")
                    if sty:
                        extras.append(f"sty={sty}")
                meta = f"<{','.join(extras)}>" if extras else ""
                cell_strs.append(f"{meta}{txt}")
            out.append(f"    R{r_idx:02d}{row_attr}: " + " | ".join(cell_strs))
        if len(rows) > max_rows:
            out.append(f"    ... ({len(rows) - max_rows} more rows omitted)")


def dump_inline_styles(soup: BeautifulSoup, out: list[str]) -> None:
    styles = soup.find_all("style")
    if not styles:
        return
    out.append("\nInline <style> blocks matching attendance/color keywords:")
    keywords = ("present", "absent", "duty", "leave", "color", "background", "green", "red", "purple", "violet", "td", "holiday")
    for st in styles:
        css = st.get_text()
        matched_lines = [
            line.strip()
            for line in css.splitlines()
            if any(k in line.lower() for k in keywords)
        ]
        for line in matched_lines[:60]:
            out.append(f"  {line}")


def pick_default_option(options: list[tuple[str, str, bool]]) -> str | None:
    for val, _, is_sel in options:
        if is_sel and val != "":
            return val
    non_empty = [val for val, _, _ in options if val != ""]
    return non_empty[-1] if non_empty else None


def submit_form_with_defaults(
    session: requests.Session,
    page_url: str,
    form_info: dict,
) -> requests.Response | None:
    data = dict(form_info["hidden"])
    for sel_name, opts in form_info["selects"].items():
        val = pick_default_option(opts)
        if val is not None:
            data[sel_name] = val
    if not form_info["selects"]:
        return None
    if form_info["method"] == "GET":
        resp = session.get(form_info["action"], params=data, timeout=15)
    else:
        resp = session.post(
            form_info["action"],
            data=data,
            headers={"Referer": page_url, "Origin": BASE_URL},
            timeout=15,
        )
    resp.raise_for_status()
    return resp


def main() -> None:
    username = os.environ.get("ETLAB_USER") or input("Username: ").strip()
    password = os.environ.get("ETLAB_PASS") or getpass.getpass("Password: ")

    session = requests.Session()
    session.headers.update(HEADERS)

    out: list[str] = []

    print("Logging in...")
    login_resp = login(session, username, password)
    login_soup = BeautifulSoup(login_resp.text, "html.parser")
    out.append("=== 1. POST-LOGIN LANDING PAGE ===")
    out.append(f"URL: {login_resp.url}")
    out.append(f"Title: {clean_text(login_soup.title.get_text()) if login_soup.title else 'N/A'}")
    dump_header_and_name_candidates(login_soup, username, out)

    # 2. Attendance landing page & tabs
    print("Fetching /ktuacademics/student/attendance...")
    att_resp = session.get(ATTENDANCE_URL, timeout=15)
    att_resp.raise_for_status()
    att_soup = BeautifulSoup(att_resp.text, "html.parser")
    out.append("\n=== 2. ATTENDANCE LANDING PAGE & TABS ===")
    out.append(f"URL: {att_resp.url}")

    tab_links: list[tuple[str, str]] = []
    for a in att_soup.find_all("a", href=True):
        href = urljoin(att_resp.url, a["href"])
        txt = clean_text(a.get_text(" ", strip=True))
        if "attendance" in href.lower() or "attendance" in txt.lower() or "duty" in txt.lower() or "day" in txt.lower() or "subject" in txt.lower():
            tab_links.append((txt, href))
            out.append(f"  Tab/Link: {txt!r} -> {href}")

    # 3. Attendance By Subject With Dutyleave
    subj_dl_url = None
    day_urls: list[tuple[str, str]] = []
    for txt, href in tab_links:
        low = txt.lower()
        if "attendance by subject" in low and ("duty" in low):
            subj_dl_url = href
        elif "attendance" in low and "subject" not in low and href != att_resp.url:
            day_urls.append((txt, href))
        elif "day" in low or "month" in low or "calendar" in low or "date" in low:
            day_urls.append((txt, href))

    if subj_dl_url:
        print(f"Fetching Subject Attendance (with Duty Leave): {subj_dl_url}")
        r = session.get(subj_dl_url, timeout=15)
        r.raise_for_status()
        s = BeautifulSoup(r.text, "html.parser")
        out.append("\n=== 3. ATTENDANCE BY SUBJECT WITH DUTYLEAVE ===")
        out.append(f"URL: {r.url}")
        forms = dump_forms(s, r.url, out)
        if forms and forms[0]["selects"]:
            r2 = submit_form_with_defaults(session, r.url, forms[0])
            if r2 is not None:
                s = BeautifulSoup(r2.text, "html.parser")
                out.append(f"After default submit URL: {r2.url}")
        dump_tables(s, out, max_rows=50, include_styles=True)
    else:
        out.append("\n=== 3. ATTENDANCE BY SUBJECT WITH DUTYLEAVE ===\n  NOT FOUND in tab links!")

    # 4. Attendance landing page forms/tables + any Day/Month calendar tabs
    out.append("\n=== 4A. ATTENDANCE LANDING PAGE CONTENT (default tab) ===")
    att_forms = dump_forms(att_soup, att_resp.url, out)
    dump_inline_styles(att_soup, out)
    dump_tables(att_soup, out, max_rows=35, include_styles=True)
    filter_forms = [f for f in att_forms if "format" not in f["selects"]]
    if filter_forms and filter_forms[0]["selects"]:
        r2 = submit_form_with_defaults(session, att_resp.url, filter_forms[0])
        if r2 is not None:
            s2 = BeautifulSoup(r2.text, "html.parser")
            out.append(f"\nAfter filter submit URL: {r2.url}")
            dump_tables(s2, out, max_rows=35, include_styles=True)

    # 5. Timetable (skip export form)
    print(f"Fetching timetable: {TIMETABLE_URL}")
    tt_resp = session.get(TIMETABLE_URL, timeout=15)
    tt_resp.raise_for_status()
    tt_soup = BeautifulSoup(tt_resp.text, "html.parser")
    out.append("\n=== 5. TIMETABLE ===")
    out.append(f"URL: {tt_resp.url}")
    tt_forms = dump_forms(tt_soup, tt_resp.url, out)
    tt_filter_forms = [f for f in tt_forms if "format" not in f["selects"]]
    if tt_filter_forms and tt_filter_forms[0]["selects"]:
        r2 = submit_form_with_defaults(session, tt_resp.url, tt_filter_forms[0])
        if r2 is not None:
            tt_soup = BeautifulSoup(r2.text, "html.parser")
            out.append(f"After filter submit URL: {r2.url}")
    dump_tables(tt_soup, out, max_rows=20, include_styles=True)

    # 6. Subject list (/student/subject) to check code <-> full name mapping
    subj_list_url = f"{BASE_URL}/student/subject"
    print(f"Fetching subjects list: {subj_list_url}")
    sl_resp = session.get(subj_list_url, timeout=15)
    if sl_resp.ok:
        sl_soup = BeautifulSoup(sl_resp.text, "html.parser")
        out.append("\n=== 6. STUDENT SUBJECTS (/student/subject) ===")
        out.append(f"URL: {sl_resp.url}")
        dump_forms(sl_soup, sl_resp.url, out)
        dump_tables(sl_soup, out, max_rows=30, include_styles=False)

    # Mask raw username anywhere in dump just in case
    report = "\n".join(out)
    if username:
        report = re.sub(re.escape(username), "<USERNAME>", report, flags=re.IGNORECASE)

    OUTPUT_FILE.write_text(report, encoding="utf-8")
    print(f"\nDone! Wrote sanitized structure dump to {OUTPUT_FILE.resolve()}")
    print("Review etlab_structure_dump.txt (redact your display name if you want) and share its contents.")


if __name__ == "__main__":
    try:
        main()
    except Exception as exc:
        print(f"Error: {exc}", file=sys.stderr)
        sys.exit(1)
