"""Only fixed event types can reach the desktop, the reader or optional email."""

from datetime import datetime
from email.message import EmailMessage
from getpass import getpass
import importlib.util
from pathlib import Path
import re
import smtplib
import ssl
import time

ROOT = Path(__file__).resolve().parents[1]
CREDENTIAL = "Kikimimi/GmailSelf"
ACCOUNT = Path(__file__).resolve().parent / ".local" / "gmail-address"
MESSAGES = {
    "T3": "Possible smoke alarm. Three beeps repeated. If you hear a smoke alarm, get outside and call emergency services.",
    "TEST": "TEST ONLY • Kikimimi notification check. No alarm reported.",
    "PING": "Voice command received on the P4.",
    "DONE": "Your timer has finished.",
    "ONE": "One-minute timer started.",
    "FIVE": "Five-minute timer started.",
    "CANCEL": "Timer cancelled.",
    "CLOCK": "Show the clock on Neonleaf.",
    "HOUSE": "Checking Tsuku over household HTTPS…",
    "TIME": "Local time",
}
SCREEN = {"PING", "DONE", "TEST", "T3", "CLOCK"}
MAIL = {"PING", "DONE", "T3"}


def read_script(name, path):
    spec = importlib.util.spec_from_file_location(name, ROOT / path)
    mod = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(mod)
    return mod


def reader(event):
    if event not in SCREEN:
        raise ValueError("Unknown display event")
    usb = read_script("reader_usb", "neonleaf/scripts/usb.py")
    with usb.connect() as port:
        if event == "CLOCK":
            reply = usb.exchange(port, op="clock", utc=int(time.time()))
            return "Clock shown" if reply.get("clock") else "Clock unavailable"
        reply = usb.exchange(port, op="notice", kind=event)
        return (
            "Notice shown" if reply.get("notice") == event else "Prior alert retained"
        )


def speak(event, *, healthy=False):
    # Spoken feedback is chosen here, never from a serial payload or agent.
    phrases = {
        "TIME": datetime.now().strftime("It is %I:%M %p."),
        "ONE": "One minute, starting now.",
        "FIVE": "Five minutes, starting now.",
        "DONE": "Time is up.",
        "CANCEL": "Timer cancelled.",
        "PING": "Message received.",
        "TEST": "This is a test of your notification panel.",
        "HOUSE": "I am online." if healthy else "I could not verify the connection.",
    }
    phrase = phrases[event]
    client = read_script("kotodama_client", "kotodama/client.py")
    reply = client.call("speak", {"text": phrase}, "tsuku")
    return reply["room"] + " · " + reply["status"]


def house():
    # Only the pinned health endpoint. No credentials or agent runs.
    tsuku = read_script("tsuku_health", "tsukumogami/scripts/client.py")
    if tsuku.LOCAL:
        raise ValueError("Simulation mode")
    status, _ = tsuku.request("/.well-known/ops/health", auth=False)
    return "Tsuku replied • " + str(status["status"])[:30]


def setup_mail():
    import win32cred

    address = (
        ACCOUNT.read_text(encoding="utf-8").strip()
        if ACCOUNT.exists()
        else input("Your own Gmail address: ").strip()
    )
    if not re.fullmatch(r"[a-zA-Z0-9.]+@gmail\.com", address):
        raise ValueError("Use your Gmail address")
    secret = getpass("Google app password (hidden): ").replace(" ", "")
    if not re.fullmatch(r"[a-zA-Z0-9]{16}", secret):
        raise ValueError("Expected a Google app password")
    with smtplib.SMTP_SSL(
        "smtp.gmail.com", 465, context=ssl.create_default_context(), timeout=12
    ) as smtp:
        smtp.login(address, secret)
    win32cred.CredWrite(
        dict(
            Type=win32cred.CRED_TYPE_GENERIC,
            TargetName=CREDENTIAL,
            UserName=address,
            CredentialBlob=secret.encode("utf-16-le"),
            Persist=win32cred.CRED_PERSIST_LOCAL_MACHINE,
        ),
        0,
    )
    print("Verified and saved to Windows Credential Manager. No mail sent.")


def mail_record():
    import win32cred

    record = win32cred.CredRead(CREDENTIAL, win32cred.CRED_TYPE_GENERIC, 0)
    address = record["UserName"]
    if ACCOUNT.exists() and address != ACCOUNT.read_text(encoding="utf-8").strip():
        raise ValueError("Saved sender does not match your configured Gmail account")
    return record


def gmail(event):
    if event not in MAIL:
        raise ValueError("Event not eligible for email")
    record = mail_record()
    address = record["UserName"]
    message = EmailMessage()
    message["From"] = message["To"] = address
    message["Subject"] = (
        "Kikimimi • "
        + {"T3": "Possible alarm sound", "PING": "Voice check", "DONE": "Timer"}[event]
    )
    message.set_content(
        MESSAGES[event]
        + "\n"
        + datetime.now().astimezone().isoformat(timespec="seconds")
        + "\nExperimental household audio monitor. No audio attached."
    )
    with smtplib.SMTP_SSL(
        "smtp.gmail.com", 465, context=ssl.create_default_context(), timeout=12
    ) as smtp:
        smtp.login(address, record["CredentialBlob"].decode("utf-16-le"))
        smtp.send_message(message)
    return "Gmail accepted the message"


class Limits:
    def __init__(self):
        self.last = {}

    def allow(self, event, now):
        if event not in MAIL or now - self.last.get(event, -1000) < (
            300 if event == "T3" else 60
        ):
            return False
        self.last[event] = now
        return True
