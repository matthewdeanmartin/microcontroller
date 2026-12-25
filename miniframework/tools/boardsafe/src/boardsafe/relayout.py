"""One time, over USB: move a board to its app's new partition table.

Only for a change that ADDS partitions in unused flash. Every partition the
board already has keeps its place and size, so its data stays where it is
(a single ``factory`` slot may become ``ota_0`` at the same address).
Anything else is refused: moving data needs an export and an import.

Order of work, so an interruption at any point leaves a board that still starts:

1. the image, chip, MAC and current table are checked (``--confirm-mac`` too);
2. the NVS partitions (ledger, accounts, settings, Wi-Fi) are copied to this PC;
3. the new, unused areas are blanked; bootloader and application are written;
4. the new partition table is written last, then read back;
5. the NVS partitions are compared with the copies.

  boardsafe-relayout --registry boards.py --board ID --port COM9 --backup-dir DIR
                     [--confirm-mac MAC]   (without it: prints the plan)
"""
from __future__ import annotations

import argparse
from datetime import datetime
import hashlib
from pathlib import Path
import tempfile
from typing import Iterable

from .boards import KINDS, SUBTYPES, Board, load, pick
from .flash import PARTITION_TABLE, esptool, parse_partition_table, read_identity, verify_partition_table
from .image import check_image, check_source

Layout = dict[str, tuple[int, int, int, int]]
FACTORY, OTA_0 = SUBTYPES['app']['factory'], SUBTYPES['app']['ota_0']
NVS = SUBTYPES['data']['nvs']


def added(old: Layout, new: Layout, flash_bytes: int) -> Layout:
    """The partitions ``new`` adds. Raises unless all of ``old`` stays put."""
    kept = set()
    for name, row in old.items():
        kind, subtype, offset, size = row
        same = [n for n, r in new.items() if r == row and (n == name or kind == KINDS['app'])]
        if not same and kind == KINDS['app'] and subtype == FACTORY:
            same = [n for n, r in new.items() if r == (kind, OTA_0, offset, size)]
        if not same:
            raise ValueError(f'The new layout moves, resizes or drops {name!r}; its data would be lost. Refusing.')
        kept.add(same[0])
    fresh = {name: row for name, row in new.items() if name not in kept}
    if not fresh:
        raise ValueError('The new layout adds nothing.')
    taken = [(PARTITION_TABLE, PARTITION_TABLE + 0x1000, 'the partition table')]
    taken += [(offset, offset + size, name) for name, (_, _, offset, size) in old.items()]
    for name, (_, _, offset, size) in fresh.items():
        if offset < PARTITION_TABLE or offset + size > flash_bytes:
            raise ValueError(f'{name!r} does not fit the {flash_bytes // 2**20} MB flash. Refusing.')
        for start, end, other in taken:
            if offset < end and start < offset + size:
                raise ValueError(f'{name!r} overlaps {other!r}. Refusing.')
        taken.append((offset, offset + size, name))
    if any(sub > FACTORY for kind, sub, _, _ in new.values() if kind == KINDS['app']) and 'otadata' not in new:
        raise ValueError('Two app slots need an otadata partition.')
    return fresh


def relayout(board: Board, port: str, image: Path, bootloader: Path, table_file: Path, backup_dir: Path,
             others: Iterable[Board], confirm_mac: str = '', allow_uncommitted: bool = False) -> bool:
    """Returns whether the board was changed."""
    others = list(others)
    new = board.layout()
    try:
        check_image(board, image, others)
        source = check_source(image.read_bytes(), allow_uncommitted)
        if parse_partition_table(table_file.read_bytes()) != new:
            raise ValueError(f'{table_file} is not {board.partitions}; rebuild the firmware.')
        if not 0 < bootloader.stat().st_size <= PARTITION_TABLE - board.bootloader_offset:
            raise ValueError(f'{bootloader} does not fit before the partition table.')
        with tempfile.TemporaryDirectory(prefix='boardsafe-') as folder:
            mac, found = read_identity(board, port, folder, others)
            old = verify_partition_table(board, found, others)
        if old == new:
            print(f'{board.id} already has the current layout. Nothing to do; use make update.')
            return False
        fresh = added(old, new, board.flash_bytes)
    except (OSError, ValueError) as error:
        raise SystemExit(f'{error} Nothing was written.') from None
    keep = {name: row for name, row in old.items() if row[0] == KINDS['data'] and row[1] == NVS}
    print(f'Board: {board.id} = {board.name}, {board.hostname}, MAC {mac}')
    print(f'Source: {source}')
    print(f'Adds: {", ".join(f"{n} at {o:#x} ({s // 1024} KiB)" for n, (_, _, o, s) in fresh.items())}')
    print(f'Copies to this PC first: {", ".join(f"{n} ({r[3] // 1024} KiB)" for n, r in keep.items())}')
    print('Nothing the board stores is moved or erased.')
    if confirm_mac.lower() != mac:
        print(f'Plan only. To do it, run again with CONFIRM_MAC={mac}')
        return False

    def tool(*args: str, last: bool = False) -> None:
        esptool(board, port, '--before', 'no_reset', '--after', board.after if last else 'no_reset', *args)

    backup_dir.mkdir(parents=True, exist_ok=True)
    stamp = datetime.now().strftime('%Y%m%d-%H%M%S')
    copies = []
    for name, (_, _, offset, size) in keep.items():
        path = backup_dir / f'{board.id}-{mac.replace(":", "")}-{stamp}-{name}-{offset:#x}.bin'
        tool('--baud', '460800', 'read_flash', hex(offset), hex(size), str(path))
        data = path.read_bytes()
        if len(data) != size:
            raise SystemExit(f'The copy of {name} is incomplete. Nothing was written.')
        print(f'Copied {name}: {path} sha256 {hashlib.sha256(data).hexdigest()}')
        copies.append((offset, path))
    for name, (kind, _, offset, size) in fresh.items():
        if kind == KINDS['data']:
            tool('erase_region', hex(offset), hex(size))
    tool('write_flash', hex(board.bootloader_offset), str(bootloader), hex(board.app_offset()), str(image))
    tool('write_flash', hex(PARTITION_TABLE), str(table_file))
    with tempfile.TemporaryDirectory(prefix='boardsafe-') as folder:
        path = Path(folder) / 'table.bin'
        tool('read_flash', hex(PARTITION_TABLE), '0x1000', str(path))
        if parse_partition_table(path.read_bytes()) != new:
            raise SystemExit('The new partition table did not read back. The stored data was not touched. '
                             f'Keep the copies in {backup_dir} and write the table again before using the board.')
    for index, (offset, path) in enumerate(copies, 1):
        tool('verify_flash', hex(offset), str(path), last=index == len(copies))
    if not copies:
        tool('flash_id', last=True)
    print(f'{board.id} has the new layout and its stored data is unchanged. Check https://{board.hostname}/.')
    return True


def main(argv: list[str] | None = None) -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--registry', required=True, type=Path)
    parser.add_argument('--board', required=True)
    parser.add_argument('--port', required=True)
    parser.add_argument('--image', type=Path, help='defaults to the board target directory')
    parser.add_argument('--bootloader', type=Path, help='defaults to bootloader.bin beside the image')
    parser.add_argument('--table', type=Path, help='defaults to partition-table.bin beside the image')
    parser.add_argument('--backup-dir', required=True, type=Path)
    parser.add_argument('--confirm-mac', default='', help='the board\'s MAC; without it only the plan is printed')
    parser.add_argument('--allow-uncommitted', action='store_true')
    args = parser.parse_args(argv)
    boards = load(args.registry)
    board = pick(boards, args.board)
    image = (args.image or board.image()).resolve()
    relayout(board, args.port, image, args.bootloader or image.parent / 'bootloader.bin',
             args.table or image.parent / 'partition-table.bin', args.backup_dir, boards.values(),
             args.confirm_mac, args.allow_uncommitted)


if __name__ == '__main__':
    main()
