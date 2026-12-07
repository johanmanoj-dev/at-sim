import argparse
import getpass
import os
import sys
import requests
from bs4 import BeautifulSoup

BASE_URL = "https://sjcetpalai.etlab.in"
LOGIN_URL = f"{BASE_URL}/user/login"

HEADERS = {
    "User-Agent": (
        "Mozilla/5.0 (Windows NT 10.0; Win64; x64) "
        "AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36"
    ),
    "Accept": "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
    "Accept-Language": "en-US,en;q=0.9",
}


def check_get_login(session: requests.Session) -> tuple[BeautifulSoup, dict[str, str]]:
    print(f"[1] GET {LOGIN_URL}")
    resp = session.get(LOGIN_URL, timeout=15)
    print(f"    Status: {resp.status_code}")
    print(f"    Final URL: {resp.url}")
    print(f"    Server: {resp.headers.get('server', 'N/A')}")
    print(f"    CF-Mitigated: {resp.headers.get('cf-mitigated', 'None')}")
    print(f"    Cookies: {dict(session.cookies)}")

    if resp.status_code in (403, 503) or "Just a moment..." in resp.text:
        print("    [!] Blocked or challenged by Cloudflare/server.")
        sys.exit(1)

    soup = BeautifulSoup(resp.text, "html.parser")
    print(f"    Page title: {soup.title.string.strip() if soup.title and soup.title.string else 'N/A'}")

    hidden_fields: dict[str, str] = {}
    print("    Form inputs found:")
    for inp in soup.find_all("input"):
        name = inp.get("name")
        inp_type = inp.get("type", "text")
        val = inp.get("value", "")
        if name:
            print(f"      - name={name!r}, type={inp_type!r}")
            if inp_type == "hidden":
                hidden_fields[name] = val

    return soup, hidden_fields


def test_post_login(session: requests.Session, hidden_fields: dict[str, str]) -> None:
    username = os.environ.get("ETLAB_USER") or input("\nUsername: ").strip()
    password = os.environ.get("ETLAB_PASS") or getpass.getpass("Password: ")

    payload = dict(hidden_fields)
    # Default Yii LoginForm field names (override if form inputs above differ)
    user_field = "LoginForm[username]"
    pass_field = "LoginForm[password]"
    payload[user_field] = username
    payload[pass_field] = password

    print(f"\n[2] POST {LOGIN_URL} (fields: {list(payload.keys())})")
    resp = session.post(
        LOGIN_URL,
        data=payload,
        headers={"Referer": LOGIN_URL, "Origin": BASE_URL},
        timeout=15,
        allow_redirects=True,
    )
    print(f"    Status: {resp.status_code}")
    print(f"    Final URL: {resp.url}")
    print(f"    Cookies: {dict(session.cookies)}")

    if resp.status_code in (403, 503) or "Just a moment..." in resp.text:
        print("    [!] POST blocked/challenged by Cloudflare/server.")
        return

    soup = BeautifulSoup(resp.text, "html.parser")
    title = soup.title.string.strip() if soup.title and soup.title.string else "N/A"
    print(f"    Page title: {title}")

    if "/user/login" not in resp.url:
        print("    [OK] Login appears to have succeeded (redirected away from /user/login)!")
    else:
        error = soup.find(class_="errorMessage") or soup.find(class_="errorSummary")
        if error:
            print(f"    [FAIL] Login error message: {error.get_text(' ', strip=True)}")
        else:
            print("    [?] Still on /user/login. Check credentials or form field names.")


def main() -> None:
    parser = argparse.ArgumentParser(description="Test Etlab login via requests.")
    parser.add_argument("--get-only", action="store_true", help="Only test GET /user/login")
    args = parser.parse_args()

    session = requests.Session()
    session.headers.update(HEADERS)

    _, hidden_fields = check_get_login(session)
    if not args.get_only:
        test_post_login(session, hidden_fields)


if __name__ == "__main__":
    main()
