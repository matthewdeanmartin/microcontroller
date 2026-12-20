"""Exercise the shipping web client against a disposable desktop server.

Run from homemail after cargo build --release. Requires Python Playwright and
Chromium. Set HOMEMAIL_BROWSER_CHANNEL=msedge to use an installed Edge browser.
"""
import base64
import imaplib
import os
import socket
import ssl
import subprocess
import tempfile
import uuid
from contextlib import ExitStack
from pathlib import Path

from playwright.sync_api import sync_playwright


APP = Path(__file__).resolve().parents[1]
EXE = APP / "target" / "release" / ("homemail.exe" if os.name == "nt" else "homemail")
PHOTO = base64.b64decode(
    "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+jP0sAAAAASUVORK5CYII="
)


def free_ports(count):
    with ExitStack() as stack:
        sockets = [stack.enter_context(socket.socket()) for _ in range(count)]
        for sock in sockets:
            sock.bind(("127.0.0.1", 0))
        return [sock.getsockname()[1] for sock in sockets]


def button(page, name):
    return page.get_by_role("button", name=name, exact=True)


def sign_in(page, url, who, password):
    page.goto(url)
    page.get_by_label("Name", exact=True).fill(who)
    page.get_by_label("Password", exact=True).fill(password)
    button(page, "Sign in").click()
    button(page, "Compose").wait_for()


def check_cached_connections(port, password):
    context = ssl.create_default_context(cafile=str(APP / "certs" / "household-ca.crt"))
    with ExitStack() as stack:
        def connect():
            tcp = socket.create_connection(("localhost", port), timeout=10)
            tls = stack.enter_context(context.wrap_socket(tcp, server_hostname="localhost"))
            wire = stack.enter_context(tls.makefile("rwb", buffering=0))
            assert wire.readline().startswith(b"* OK")
            return wire

        active = connect()
        active.write(f"t LOGIN alice {password}\r\n".encode())
        assert active.readline().startswith(b"t OK")
        data = b"From: alice@home.local\r\nSubject: cache-slot test\r\n\r\nhello\r\n"
        active.write(f"t APPEND Drafts {{{len(data)}}}\r\n".encode())
        assert active.readline().startswith(b"+")
        # Two cached connections and the unfinished APPEND occupy all workers.
        connect()
        connect()
        connect()
        active.write(data + b"\r\n")
        assert active.readline().startswith(b"t OK")


def exercise(browser, url, passwords, imap_port):
    phone = browser.new_page(viewport={"width": 390, "height": 844}, ignore_https_errors=True)
    tablet = browser.new_page(viewport={"width": 820, "height": 1180}, ignore_https_errors=True)
    subject = "Family " + uuid.uuid4().hex
    sign_in(phone, url, "alice", passwords["alice"])
    button(phone, "Compose").click()
    phone.get_by_label("To", exact=True).fill("bob")
    phone.get_by_label("Subject").fill(subject)
    phone.get_by_label("Message", exact=True).fill("Héllo 家")
    phone.locator('input[type=file]').set_input_files(
        {"name": "photo.png", "mimeType": "image/png", "buffer": PHOTO}
    )
    button(phone, "Save draft").click()
    phone.locator(".subject", has_text=subject).click()
    phone.get_by_label("Message", exact=True).fill("From the phone")

    def drop_response(route):
        assert route.fetch().ok
        route.abort()

    phone.route("**/mail-api/send?*", drop_response, times=1)
    button(phone, "Send").click()
    button(phone, "Retry send").click()
    phone.locator(".subject", has_text=subject).wait_for()
    context = ssl.create_default_context(cafile=str(APP / "certs" / "household-ca.crt"))
    for account, folder in (("alice", "Sent"), ("bob", "INBOX")):
        with imaplib.IMAP4_SSL("localhost", imap_port, ssl_context=context) as client:
            client.login(account, passwords[account])
            client.select(folder)
            uid, = client.uid("search", None, "SUBJECT", '"'+subject+'"')[1][0].split()
            result = client.uid("fetch", uid, "(BODY.PEEK[2])")
            assert base64.b64decode(result[1][0][1]) == PHOTO

    sign_in(tablet, url, "bob", passwords["bob"])
    tablet.locator(".subject", has_text=subject).click()
    tablet.get_by_text("From the phone", exact=True).wait_for()
    button(tablet, "Reply").click()
    tablet.get_by_label("Message", exact=True).fill("From the tablet")
    button(tablet, "Send").click()
    tablet.locator(".subject", has_text="Re: " + subject).wait_for()
    button(phone, "Inbox").click()
    phone.locator(".subject", has_text="Re: " + subject).click()
    phone.get_by_text("From the tablet", exact=True).wait_for()
    phone.get_by_label("Move to folder").select_option("Trash")
    button(phone, "Trash").click()
    phone.locator(".subject", has_text="Re: " + subject).wait_for()
    bodies = []
    phone.on("request", lambda req: bodies.append(req.url) if "/mail-api/raw?" in req.url else None)
    with phone.expect_response(lambda r: "/mail-api/sync?" in r.url and r.ok):
        button(phone, "Refresh").click()
    assert not bodies

    button(phone, "Sign out").click()
    phone.get_by_label("Password").wait_for()
    count = phone.evaluate("""async () => {
        const db = await new Promise(resolve => {
            const req = indexedDB.open('homemail'); req.onsuccess = () => resolve(req.result);
        });
        return new Promise(resolve => {
            const req = db.transaction('mail').objectStore('mail').count();
            req.onsuccess = () => resolve(req.result);
        });
    }""")
    assert count == 0
    sign_in(phone, url, "bob", passwords["bob"])
    phone.locator(".subject", has_text=subject).wait_for()
    button(phone, "Trash").click()
    phone.get_by_text("No messages yet").wait_for()


def main():
    with tempfile.TemporaryDirectory() as data:
        http, https, smtp, imap = free_ports(4)
        env = dict(os.environ, HOMEMAIL_DATA=data)
        for service, port in zip(("HTTP", "HTTPS", "SMTP", "IMAP"), (http, https, smtp, imap)):
            env["HOMEMAIL_" + service] = f"127.0.0.1:{port}"
        passwords = {
            name: subprocess.check_output(
                [EXE, "add-user", name, "--generate"], env=env, cwd=APP, encoding="utf-8"
            ).strip()
            for name in ("alice", "bob")
        }
        server = subprocess.Popen([EXE], cwd=APP, env=env)
        try:
            with sync_playwright() as playwright:
                check_cached_connections(imap,passwords["alice"])
                browser = playwright.chromium.launch(channel=os.getenv("HOMEMAIL_BROWSER_CHANNEL"))
                exercise(browser, f"https://localhost:{https}", passwords, imap)
                browser.close()
        finally:
            server.terminate()
            server.wait()
    print("Phone and tablet mailbox flow passed")


if __name__ == "__main__":
    main()
