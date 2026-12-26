# /// script
# requires-python = ">=3.12"
# dependencies = []
# ///
"""Share port 443 on this PC's home-network address between several apps.

Runs Traefik as a Windows sign-in task. Routes are in routes.yml. The program,
its log and this PC's settings are in ~/.traefik.
"""

import argparse
import ctypes
import getpass
import hashlib
import io
import ipaddress
import json
import os
import re
import shutil
import socket
import ssl
import subprocess
import sys
import tempfile
import time
import urllib.request
import zipfile
from pathlib import Path
from xml.sax.saxutils import escape

VERSION = "3.8.3"
# From traefik_v3.8.3_checksums.txt. Change both together.
ZIP_SHA256 = "2f364fbc860e38cecf189fae82c4fb52ba324330490241816267e93226a81d82"
URL = f"https://github.com/traefik/traefik/releases/download/v{VERSION}/traefik_v{VERSION}_windows_amd64.zip"

HERE = Path(__file__).resolve().parent
ROUTES = HERE / "routes.yml"
HOME = Path.home() / ".traefik"
EXE = HOME / f"traefik-{VERSION}.exe"
SETTINGS = HOME / "settings.json"
TASK = RULE = "Traefik LAN proxy"
PORT = 443


def quiet(*args: str) -> subprocess.CompletedProcess:
    return subprocess.run(args, capture_output=True, text=True, errors="replace")


def addresses() -> list[ipaddress.IPv4Address]:
    found = socket.getaddrinfo(socket.gethostname(), None, socket.AF_INET)
    return sorted({ipaddress.IPv4Address(info[4][0]) for info in found})


def lan_address() -> str | None:
    """This PC's address on the saved home network, or None when it is away."""
    network = ipaddress.ip_network(json.loads(SETTINGS.read_text("utf-8"))["lan"])
    return next((str(a) for a in addresses() if a in network), None)


def save_settings(lan: str | None) -> None:
    if lan is None:
        if SETTINGS.exists():
            return
        home = [a for a in addresses() if a in ipaddress.ip_network("192.168.0.0/16")]
        if len(home) != 1:
            sys.exit(f"Say which network is home, for example LAN=192.168.1.0/24. Found: {[str(a) for a in addresses()]}")
        lan = str(ipaddress.ip_network(f"{home[0]}/24", strict=False))
    network = ipaddress.ip_network(lan)
    if not network.is_private or network.is_loopback:
        sys.exit("The network has to be a private one.")
    SETTINGS.write_text(json.dumps({"lan": str(network)}, indent=2) + "\n", "utf-8")


def download() -> None:
    if EXE.exists():
        return
    print(f"Downloading Traefik {VERSION}")
    with urllib.request.urlopen(URL, timeout=60) as reply:
        data = reply.read()
    if hashlib.sha256(data).hexdigest() != ZIP_SHA256:
        sys.exit("The download does not match its checksum. Nothing was installed.")
    part = EXE.with_suffix(".part")
    with zipfile.ZipFile(io.BytesIO(data)) as archive, archive.open("traefik.exe") as src, part.open("wb") as dst:
        shutil.copyfileobj(src, dst)
    part.replace(EXE)


def firewall() -> None:
    """Let the home subnet in, on networks Windows calls Private. Needs an administrator."""
    if not ctypes.windll.shell32.IsUserAnAdmin():
        print("Run this once more from an administrator Git Bash to add the firewall rule.")
        return
    quiet("netsh", "advfirewall", "firewall", "delete", "rule", f"name={RULE}")
    made = quiet(
        "netsh", "advfirewall", "firewall", "add", "rule", f"name={RULE}", "dir=in", "action=allow",
        f"program={EXE}", "protocol=TCP", f"localport={PORT}", "profile=private", "remoteip=localsubnet",
    )  # fmt: skip
    if made.returncode:
        sys.exit(f"The firewall rule was not added: {made.stdout.strip()}")


def register() -> None:
    uv = shutil.which("uv") or sys.exit("uv is not on PATH.")
    user = f"{os.environ['USERDOMAIN']}\\{getpass.getuser()}"
    conhost = Path(os.environ["SYSTEMROOT"]) / "System32" / "conhost.exe"
    arguments = f'--headless "{uv}" run --no-project --script "{HERE / "proxy.py"}" run'
    xml = f"""<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo><Description>Shares port 443 on the home network between local apps</Description></RegistrationInfo>
  <Triggers><LogonTrigger><UserId>{escape(user)}</UserId></LogonTrigger></Triggers>
  <Principals><Principal id="me"><UserId>{escape(user)}</UserId><LogonType>InteractiveToken</LogonType><RunLevel>LeastPrivilege</RunLevel></Principal></Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <StartWhenAvailable>true</StartWhenAvailable>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <RestartOnFailure><Interval>PT1M</Interval><Count>3</Count></RestartOnFailure>
  </Settings>
  <Actions Context="me"><Exec><Command>{escape(str(conhost))}</Command><Arguments>{escape(arguments)}</Arguments></Exec></Actions>
</Task>
"""
    with tempfile.TemporaryDirectory() as folder:
        file = Path(folder) / "task.xml"
        file.write_text(xml, "utf-16")
        made = quiet("schtasks", "/Create", "/F", "/TN", TASK, "/XML", str(file))
    if made.returncode:
        sys.exit(f"The sign-in task was not created: {made.stderr.strip()}")


def run() -> None:
    """Keep Traefik on the home address, following it when it changes."""
    log = HOME / "traefik.log"
    if log.exists() and log.stat().st_size > 5_000_000:
        log.replace(HOME / "traefik.old.log")
    while True:
        address = lan_address()
        if address is None:
            time.sleep(20)
            continue
        child = subprocess.Popen([
            str(EXE),
            f"--entrypoints.lan.address={address}:{PORT}",
            f"--providers.file.filename={ROUTES}",
            "--providers.file.watch=true",
            "--global.checknewversion=false",
            "--global.sendanonymoususage=false",
            "--log.level=INFO",
            f"--log.filepath={log}",
        ])  # fmt: skip
        try:
            while child.poll() is None and lan_address() == address:
                time.sleep(20)
        finally:
            child.kill()
            child.wait()
        time.sleep(5)


def start() -> None:
    if quiet("schtasks", "/Run", "/TN", TASK).returncode:
        sys.exit("Run make install first.")


def stop() -> None:
    quiet("schtasks", "/End", "/TN", TASK)
    quiet("taskkill", "/F", "/IM", EXE.name)


def certificate(address: str, name: str | None) -> str:
    """A short fingerprint of the certificate served there. It is compared, not trusted."""
    host, port = address.rsplit(":", 1)
    context = ssl.create_default_context()
    context.check_hostname = False
    context.verify_mode = ssl.CERT_NONE
    try:
        with socket.create_connection((host, int(port)), 5) as raw, context.wrap_socket(raw, server_hostname=name) as tls:
            return hashlib.sha256(tls.getpeercert(binary_form=True)).hexdigest()[:12]
    except OSError as error:
        return f"no answer ({type(error).__name__})"


def routes() -> list[tuple[str, str]]:
    """Name and backend of each route. Reads only the simple layout routes.yml uses."""
    text = re.sub(r"^\s*#.*$", "", ROUTES.read_text("utf-8"), flags=re.M)
    routers, services = text.split("  services:", 1)
    backends = dict(re.findall(r"^    ([\w-]+):\s*\n\s+loadBalancer:\s*\n\s+servers: \[\{ address: \"([^\"]+)\"", services, re.M))
    return [(n, backends[s]) for n, s in re.findall(r"HostSNI\(`([^`]+)`\)(?:\s*\n\s+priority: \d+)?\s*\n\s+service: ([\w-]+)", routers)]


def status() -> None:
    address = lan_address() if SETTINGS.exists() else None
    print(f"Home address: {address or 'not on the home network'}")
    bad = address is None
    for name, backend in routes() if address else []:
        sni = None if name == "*" else name
        through, direct = certificate(f"{address}:{PORT}", sni), certificate(backend, sni)
        ok = through == direct and "no answer" not in direct
        bad |= not ok
        note = "ok" if ok else f"PROBLEM: through the proxy {through}, directly {direct}"
        print(f"  {'(no name)' if name == '*' else name:<22} -> {backend:<16} {note}")
    sys.exit(bad)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action", choices=["install", "run", "start", "stop", "status", "remove"])
    parser.add_argument("--lan", help="home network, such as 192.168.1.0/24")
    options = parser.parse_args()
    match options.action:
        case "install":
            HOME.mkdir(exist_ok=True)
            save_settings(options.lan)
            download()
            firewall()
            stop()
            register()
            start()
            time.sleep(6)
            status()
        case "remove":
            stop()
            quiet("schtasks", "/Delete", "/F", "/TN", TASK)
            if ctypes.windll.shell32.IsUserAnAdmin():
                quiet("netsh", "advfirewall", "firewall", "delete", "rule", f"name={RULE}")
            else:
                print(f'The firewall rule "{RULE}" is still there. Removing it needs an administrator.')
            print(f"Removed. {HOME} is still there.")
        case action:
            {"run": run, "start": start, "stop": stop, "status": status}[action]()


if __name__ == "__main__":
    main()
