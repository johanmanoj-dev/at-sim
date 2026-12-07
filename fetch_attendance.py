import getpass
import os
import sys
from urllib.parse import urljoin
import requests
from bs4 import BeautifulSoup

BASE_URL = "https://sjcetpalai.etlab.in"
LOGIN_URL = f"{BASE_URL}/user/login"
ATTENDANCE_URL = f"{BASE_URL}/ktuacademics/student/attendance"
TIMETABLE_URL = f"{BASE_URL}/student/timetable"

HEADERS = {
    "User-Agent": (
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) "
        "AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
    ),
    "Accept": "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
    "Accept-Language": "en-US,en;q=0.9",
}


def login(session: requests.Session, username: str, password: str) -> None:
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


def find_subject_attendance_url(soup: BeautifulSoup, include_dutyleave: bool = True) -> str:
    """Find the 'Attendance By Subject' (or 'with dutyleave') tab link."""
    target = "attendance by subject with dutyleave" if include_dutyleave else "attendance by subject"
    for a in soup.find_all("a", href=True):
        text = " ".join(a.get_text(" ", strip=True).split()).lower()
        if text == target:
            return urljoin(ATTENDANCE_URL, a["href"])
    for a in soup.find_all("a", href=True):
        text = " ".join(a.get_text(" ", strip=True).split()).lower()
        if "attendance by subject" in text and (not include_dutyleave or "dutyleave" in text or "duty leave" in text):
            return urljoin(ATTENDANCE_URL, a["href"])
    raise RuntimeError(f"Could not find {target!r} link on the attendance page.")


def parse_form_details(
    soup: BeautifulSoup, page_url: str
) -> tuple[str, str, dict[str, str], dict[str, list[tuple[str, str]]]]:
    """Find the form containing the semester dropdown and extract its method, action, hidden inputs, and selects."""
    sem_select = soup.find("select", {"name": "semester"}) or soup.find("select", {"id": "semester"})
    if not sem_select:
        return "post", page_url, {}, {}

    form = sem_select.find_parent("form")
    method = (form.get("method", "post") if form else "post").lower()
    action = urljoin(page_url, form.get("action", "") if form else "") or page_url

    hidden: dict[str, str] = {}
    scope = form or soup
    for inp in scope.find_all("input"):
        name = inp.get("name")
        if name and inp.get("type") == "hidden":
            hidden[name] = inp.get("value", "")

    selects: dict[str, list[tuple[str, str]]] = {}
    for sel in scope.find_all("select"):
        sel_name = sel.get("name") or sel.get("id")
        if not sel_name:
            continue
        selects[sel_name] = [
            (opt.get("value", ""), opt.get_text(strip=True))
            for opt in sel.find_all("option")
            if opt.get("value", "") != ""
        ]

    return method, action, hidden, selects


def prompt_semester(semesters: list[tuple[str, str]]) -> tuple[str, str]:
    print("\nAvailable Semesters:")
    for val, label in semesters:
        print(f"  [{val}] {label}")

    valid = {val: label for val, label in semesters}
    while True:
        choice = input("\nEnter semester number: ").strip()
        if choice in valid:
            return choice, valid[choice]
        print(f"Invalid choice {choice!r}. Choose one of: {', '.join(valid.keys())}")


def print_tables(soup: BeautifulSoup) -> None:
    tables = soup.find_all("table")
    if not tables:
        print("No tables found on page.")
        body_text = soup.body.get_text("\n", strip=True) if soup.body else soup.get_text("\n", strip=True)
        for line in body_text.splitlines()[:40]:
            print(" ", line)
        return

    for idx, table in enumerate(tables, start=1):
        print(f"\n--- Table {idx} ---")
        for row in table.find_all("tr"):
            cells = [" ".join(c.get_text(" ", strip=True).split()) for c in row.find_all(["th", "td"])]
            if any(cells):
                print(" | ".join(cells))


def show_attendance_with_dutyleave(session: requests.Session) -> None:
    att_resp = session.get(ATTENDANCE_URL, timeout=15)
    att_resp.raise_for_status()
    if "/user/login" in att_resp.url:
        raise RuntimeError("Session expired — redirected back to login.")

    att_soup = BeautifulSoup(att_resp.text, "html.parser")
    subj_url = find_subject_attendance_url(att_soup, include_dutyleave=True)

    subj_resp = session.get(subj_url, timeout=15)
    subj_resp.raise_for_status()
    subj_soup = BeautifulSoup(subj_resp.text, "html.parser")

    method, action, hidden, selects = parse_form_details(subj_soup, subj_resp.url)
    semesters = selects.get("semester", [])

    if semesters:
        sem_val, sem_label = prompt_semester(semesters)
        print(f"\nFetching subject-wise attendance (with duty leave) for {sem_label}...")
        data = {**hidden, "semester": sem_val}
        if method == "get":
            res = session.get(action, params=data, timeout=15)
        else:
            res = session.post(
                action,
                data=data,
                headers={"Referer": subj_resp.url, "Origin": BASE_URL},
                timeout=15,
            )
        res.raise_for_status()
        subj_soup = BeautifulSoup(res.text, "html.parser")

    print_tables(subj_soup)


def show_timetable(session: requests.Session) -> None:
    print(f"\nFetching timetable from {TIMETABLE_URL}...")
    resp = session.get(TIMETABLE_URL, timeout=15)
    resp.raise_for_status()
    if "/user/login" in resp.url:
        raise RuntimeError("Session expired — redirected back to login.")

    soup = BeautifulSoup(resp.text, "html.parser")
    title = soup.title.string.strip() if soup.title and soup.title.string else "Timetable"
    print(f"Page Title: {title}")
    print_tables(soup)


def menu_loop(session: requests.Session) -> None:
    actions = {
        "1": ("Attendance by Subject (with Duty Leave)", show_attendance_with_dutyleave),
        "2": ("Current Semester Timetable", show_timetable),
    }

    while True:
        print("\n=== Etlab Menu ===")
        for key, (label, _) in actions.items():
            print(f"  [{key}] {label}")
        print("  [0] Exit")

        choice = input("\nSelect an option: ").strip()
        if choice == "0":
            print("Bye!")
            break

        entry = actions.get(choice)
        if not entry:
            print("Invalid option. Please choose 1, 2, or 0.")
            continue

        try:
            entry[1](session)
        except Exception as exc:
            print(f"Error: {exc}", file=sys.stderr)


def main() -> None:
    username = os.environ.get("ETLAB_USER") or input("Username: ").strip()
    password = os.environ.get("ETLAB_PASS") or getpass.getpass("Password: ")

    session = requests.Session()
    session.headers.update(HEADERS)

    try:
        login(session, username, password)
        print("Logged in!")
        menu_loop(session)
    except Exception as exc:
        print(f"Error: {exc}", file=sys.stderr)
        sys.exit(1)


if __name__ == "__main__":
    main()
