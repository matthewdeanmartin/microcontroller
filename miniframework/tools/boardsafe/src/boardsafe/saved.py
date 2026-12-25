"""Undo an update: the application a board ran before it, kept on this PC.

``boardsafe-update --save-dir DIR`` reads the running application back before
replacing it. This puts the newest saved one back, with the same checks of
chip, MAC and partition table; data partitions are never written:

  boardsafe-undo --registry boards.py --board ID --port COM9 --save-dir DIR [--file PATH]

If the newer firmware changed how it stores data, the older one may refuse
to read it (it must not misread it); then install a fixed build instead.

A saved application holds the household's Wi-Fi password and the board's TLS
key, so DIR must be git-ignored.
"""
from __future__ import annotations

import argparse
from datetime import datetime
import hashlib
from pathlib import Path
import struct
import tempfile
import zlib

from .boards import KINDS, Board, load, pick
from .image import source_of

Layout = dict[str, tuple[int, int, int, int]]


def image_size(data: bytes) -> int | None:
    """Length of the application image at the start of ``data``; None if it is
    not a complete one (blank, or a write that was interrupted)."""
    if len(data) < 24 or data[0] != 0xE9:
        return None
    at = 24
    for _ in range(data[1]):
        if at + 8 > len(data):
            return None
        at += 8 + struct.unpack_from('<I', data, at + 4)[0]
    at = (at + 16) & ~15  # a checksum byte ends the last 16-byte block
    if data[23] != 1 or at + 32 > len(data):  # every app here has its SHA-256 appended
        return None
    return at + 32 if hashlib.sha256(data[:at]).digest() == data[at:at + 32] else None


def running_slot(layout: Layout, otadata: bytes) -> tuple[int, int]:
    """(offset, size) of the application the bootloader starts."""
    slots = sorted(((sub, at, size) for kind, sub, at, size in layout.values() if kind == KINDS['app']))
    ota = [(at, size) for sub, at, size in slots if sub >= 0x10]
    newest = 0
    for entry in (otadata[:32], otadata[0x1000:0x1020]):
        if len(entry) == 32:
            sequence, crc = struct.unpack_from('<I', entry)[0], struct.unpack_from('<I', entry, 28)[0]
            state = struct.unpack_from('<I', entry, 24)[0]
            # 3 and 4: the image was marked invalid, or its trial was aborted.
            if sequence != 0xFFFFFFFF and state not in (3, 4) and zlib.crc32(entry[:4], 0xFFFFFFFF) == crc:
                newest = max(newest, sequence)
    if ota and newest:
        return ota[(newest - 1) % len(ota)]
    return slots[0][1:]


def newest(board: Board, folder: Path) -> Path:
    files = sorted(folder.glob(f'{board.id}-{board.mac.replace(":", "")}-*-app.bin'))
    if not files:
        raise SystemExit(f'No saved application of {board.id} in {folder}.')
    return files[-1]


def save(board: Board, port: str, layout: Layout, folder: Path, about: int, new: bytes) -> Path | None:
    """Reads the running application to ``folder``. ``about``: bytes to read at
    first (more follow only if the application is longer)."""
    from .flash import esptool

    def read(at: int, size: int) -> bytes:
        with tempfile.TemporaryDirectory(prefix='boardsafe-') as temp:
            path = Path(temp) / 'part.bin'
            esptool(board, port, '--baud', '460800', '--before', 'no_reset', '--after', 'no_reset',
                    'read_flash', hex(at), hex(size), str(path))
            return path.read_bytes()

    otadata = read(*layout['otadata'][2:]) if 'otadata' in layout else b''
    at, slot = running_slot(layout, otadata)
    data = read(at, min(slot, (about + 0xFFFF) & ~0xFFFF))
    size = image_size(data)
    if size is None and len(data) < slot and data[:1] == b'\xe9':
        data += read(at + len(data), slot - len(data))
        size = image_size(data)
    if size is None:
        print('No complete application on the board to save (an interrupted update?).')
        return None
    data = data[:size]
    if new.startswith(data):
        print('The board already has this application; nothing to save.')
        return None
    folder.mkdir(parents=True, exist_ok=True)
    stamp = datetime.now().strftime('%Y%m%d-%H%M%S')
    path = folder / f'{board.id}-{board.mac.replace(":", "")}-{stamp}-app.bin'
    path.write_bytes(data)
    source = source_of(data)
    print(f'Saved the running application ({"app %s, framework %s" % source if source else "no recorded commits"}): {path}')
    return path


def undo(board: Board, port: str, path: Path, others: list[Board]) -> None:
    from .flash import esptool, read_identity, verify_partition_table

    data = path.read_bytes()
    if image_size(data) != len(data) or int.from_bytes(data[12:14], 'little') != board.image_chip_id:
        raise SystemExit(f'{path} is not a complete application for {board.chip}. Nothing was written.')
    with tempfile.TemporaryDirectory(prefix='boardsafe-') as folder:
        try:
            _, table = read_identity(board, port, folder, others)
            layout = verify_partition_table(board, table, others)
        except ValueError as error:
            raise SystemExit(str(error)) from None
    offset = board.app_offset()
    if len(data) > next(row[3] for row in layout.values() if row[0] == KINDS['app'] and row[2] == offset):
        raise SystemExit(f'{path} does not fit the application partition. Nothing was written.')
    if 'otadata' in layout:
        _, _, at, length = layout['otadata']
        esptool(board, port, '--before', 'no_reset', '--after', 'no_reset', 'erase_region', hex(at), hex(length))
    esptool(board, port, '--before', 'no_reset', '--after', board.after, 'write_flash', hex(offset), str(path))
    print(f'{board.id} has its earlier application back: {path.name}. Check https://{board.hostname}/.')


def main(argv: list[str] | None = None) -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--registry', required=True, type=Path)
    parser.add_argument('--board', required=True)
    parser.add_argument('--port', required=True)
    parser.add_argument('--save-dir', required=True, type=Path)
    parser.add_argument('--file', type=Path, help='a saved application; defaults to the newest')
    args = parser.parse_args(argv)
    boards = load(args.registry)
    board = pick(boards, args.board)
    undo(board, args.port, args.file or newest(board, args.save_dir), list(boards.values()))


if __name__ == '__main__':
    main()
