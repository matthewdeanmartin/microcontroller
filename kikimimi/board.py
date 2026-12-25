"""USB identity and local events. The P4 never sends PCM data."""

import serial
from serial.tools import list_ports

BRIDGE = "5CF7153817"
MAC = "e8f60ae81d6e"


def port_name():
    ports = [p.device for p in list_ports.comports() if p.serial_number == BRIDGE]
    if len(ports) != 1:
        raise RuntimeError("Connect Tsuku using its CH343 programming cable.")
    return ports[0]


def connect():
    port = serial.Serial(None, 115200, timeout=0.15, write_timeout=2)
    port.dtr = port.rts = False
    port.port = port_name()
    port.open()
    return port


def send(port, text):
    port.write(b"\n" + text.encode("ascii") + b"\n")


def receive(port):
    raw = port.read_until(b"\n", 160).strip()
    if raw.startswith(b"KIKI1 ") and raw.isascii():
        return raw[6:].decode("ascii")
    return None
