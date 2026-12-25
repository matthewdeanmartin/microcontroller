"""Capture a board's boot log over USB and say how the boot went.

Usage: boardsafe-bootlog --registry boards.py --board ID --port COMn [--no-reset] [--seconds 90]

The board is restarted first the way its registry entry says works (some
boards' plain USB reset leaves them in download mode). Nothing is written to
flash. ``--no-reset`` only listens.

Prints the log, then a SUMMARY line. Exit codes: 0 the firmware reached
"Ready at"; 2 the build has no Wi-Fi credentials; 3 it could not join Wi-Fi
(it keeps retrying); 1 anything else.
"""
from __future__ import annotations

import argparse
from pathlib import Path
import re
import sys
import time

from .boards import load, pick
from .flash import esptool, verify_mac

DONE = ('Ready at', 'No Wi-Fi in this build', 'Setup network')


def summarize(text: str) -> int:
    """Describe a boot log (pure: no serial port)."""
    ready = re.search(r'Ready at (\S+)(?: \(https?://([\d.]+)/)?', text)
    if ready:
        print(f"\nSUMMARY: ready, address {ready[2] or ready[1]}")
        return 0
    if 'No Wi-Fi in this build' in text:
        print('\nSUMMARY: no Wi-Fi credentials in this build')
        return 2
    setup = re.search(r'Setup network (\S+) is up', text)
    if setup:
        print(f'\nSUMMARY: setup mode, network {setup[1]} (no working Wi-Fi saved)')
        return 1
    joins = re.findall(r'Could not join (\S+) \(([^)]*)\)', text)
    joins += [('the Wi-Fi network', why) for why in re.findall(r'Wi-Fi connect failed \(([^)]*)\)', text)]
    if joins:
        ssid, why = joins[-1]
        print(f'\nSUMMARY: could not join {ssid} ({why}) in {len(joins)} attempts; the board keeps retrying')
        return 3
    if 'waiting for download' in text:
        print('\nSUMMARY: the chip is in download mode (firmware not running); run this again, or press RST')
        return 1
    crashed = re.search(r'panic|abort\(\) was called|Guru Meditation|Error: ', text)
    reason = 'the firmware reported an error' if crashed else 'nothing more within the time limit'
    print(f'\nSUMMARY: boot did not reach "Ready at" ({reason}); see the log above')
    return 1


def open_port(name: str):
    import serial

    port = serial.Serial()
    port.port = name
    port.baudrate = 115200
    port.timeout = 0.2
    # Both lines low: opening must not reset the chip or select download mode.
    port.dtr = False
    port.rts = False
    for _ in range(100):  # the port reappears a moment after the reset
        try:
            port.open()
            return port
        except serial.SerialException:
            time.sleep(0.1)
    raise SystemExit(f'Could not open {name}; close any serial monitor using it')


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--registry', required=True, type=Path)
    parser.add_argument('--board', required=True)
    parser.add_argument('--port', required=True)
    parser.add_argument('--seconds', type=float, default=90)
    parser.add_argument('--no-reset', action='store_true')
    args = parser.parse_args(argv)
    boards = load(args.registry)
    board = pick(boards, args.board)
    if not args.no_reset:
        output = esptool(board, args.port, '--before', board.before, '--after', board.after, 'read_mac', capture=True)
        try:
            verify_mac(board, output, boards.values())
        except ValueError as error:
            raise SystemExit(str(error)) from None
    port = open_port(args.port)
    deadline = time.monotonic() + args.seconds
    text = ''
    while time.monotonic() < deadline:
        chunk = port.read(4096).decode('utf-8', 'replace')
        if chunk:
            sys.stdout.write(chunk)
            sys.stdout.flush()
            text += chunk
            if any(word in text for word in DONE):
                deadline = min(deadline, time.monotonic() + 2)
    port.close()
    return summarize(text)


if __name__ == '__main__':
    sys.exit(main())
