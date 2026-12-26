"""Whole updates and re-layouts against a simulated board: no esptool, no port."""
from dataclasses import replace
from pathlib import Path
import struct
import hashlib
import zlib

import pytest

from boardsafe import flash, relayout, saved
from boardsafe.boards import Board
from boardsafe.flash import chip_mac, update
from boardsafe.image import check_source

MAC = 'ac:a7:04:2c:2c:04'
CLEAN = b'MFW-SOURCE:0123456789:abcdef0123;'
V1 = """nvs, data, nvs, 0x9000, 0x6000,
phy_init, data, phy, 0xf000, 0x1000,
factory, app, factory, 0x10000, 0x100000,
ledger, data, nvs, 0x110000, 0x100000,
"""
V2 = V1.replace('factory, app, factory', 'ota_0, app, ota_0') + """coredump, data, coredump, 0x210000, 0x10000,
otadata, data, ota, 0x220000, 0x2000,
ota_1, app, ota_1, 0x230000, 0x100000,
"""


def table(rows) -> bytes:
    return b''.join(struct.pack('<HBBII16sI', 0x50AA, *row, name.encode(), 0) for name, row in rows.items()) + b'\xff' * 32


class Chip:
    """Flash contents plus the few esptool commands boardsafe uses."""

    def __init__(self, layout, mac=MAC):
        self.flash = bytearray(b'\xff' * 0x400000)
        self.mac, self.log, self.fail_at = mac, [], None
        self.put(0x8000, table(layout))
        self.put(layout['ledger'][2], b'eleven members, 26 transactions')

    def put(self, at, data):
        self.flash[at:at + len(data)] = data

    def esptool(self, board, port, *args, capture=False):
        args = list(args)
        after = args[args.index('--after') + 1]
        words = [a for a in args if not a.startswith('--')]
        command = next(w for w in words if w.endswith(('_flash', '_region', '_id')))
        rest = words[words.index(command) + 1:]
        self.log.append((command, rest[0] if rest else '', after))
        if self.fail_at == len(self.log):
            raise RuntimeError('cable pulled')
        if command == 'read_flash':
            Path(rest[2]).write_bytes(self.flash[int(rest[0], 0):int(rest[0], 0) + int(rest[1], 0)])
        elif command == 'erase_region':
            self.put(int(rest[0], 0), b'\xff' * int(rest[1], 0))
        elif command == 'write_flash':
            for at, name in zip(rest[::2], rest[1::2]):
                self.put(int(at, 0), Path(name).read_bytes())
        elif command == 'verify_flash':
            data = Path(rest[1]).read_bytes()
            assert self.flash[int(rest[0], 0):][:len(data)] == data, 'stored data changed'
        return f'Chip is ESP32-S3\nMAC: {self.mac}\n'

    def app(self, size=64):
        return bytes(self.flash[0x10000:0x10000 + size])


@pytest.fixture
def world(tmp_path, monkeypatch):
    (tmp_path / 'v1.csv').write_text(V1)
    (tmp_path / 'v2.csv').write_text(V2)
    board = Board(id='s3', name='Bank', app='bank', chip='esp32s3', target='t', flash_size='4MB', bootloader_offset=0,
                  hostname='bank.local', mac=MAC, target_dir=str(tmp_path / 'out'), binary='bank', partitions='v2.csv',
                  older_partitions=('v1.csv',), web_dir='web', root=tmp_path, after='watchdog_reset')
    header = bytearray(b'\xe9' + b'\0' * 23)
    header[12:14] = (9).to_bytes(2, 'little')
    out = board.image().parent
    out.mkdir(parents=True)
    board.image().write_bytes(bytes(header) + board.marker + CLEAN + b'new firmware')
    (out / 'bootloader.bin').write_bytes(b'\xe9 rollback bootloader')
    (out / 'partition-table.bin').write_bytes(table(board.layout()))

    def attach(chip):
        monkeypatch.setattr(flash, 'esptool', chip.esptool)
        monkeypatch.setattr(relayout, 'esptool', chip.esptool)
        return chip
    return board, attach


def built(text: bytes) -> bytes:
    """A complete application image, as esptool makes them."""
    header = bytearray(b'\xe9\x01' + b'\0' * 22)
    header[12:14], header[23] = (9).to_bytes(2, 'little'), 1
    body = bytes(header) + struct.pack('<II', 0x3C000000, len(text)) + text
    body += b'\0' * (16 - len(body) % 16)
    return body + hashlib.sha256(body).digest()


def boot_entry(sequence: int, state: int = 2) -> bytes:
    number = struct.pack('<I', sequence)
    return number + b'\xff' * 20 + struct.pack('<II', state, zlib.crc32(number, 0xFFFFFFFF))


@pytest.mark.parametrize('slot', ['ota_0', 'ota_1'])
def test_undo_puts_back_the_app_that_was_running(world, tmp_path, slot):
    board, attach = world
    chip = attach(Chip(board.layout()))
    old = built(b'old firmware ' + b'x' * 100_000)  # longer than the new one: read in two parts
    chip.put(board.layout()[slot][2], old)
    chip.put(0x220000, boot_entry(1))
    if slot == 'ota_1':
        chip.put(0x221000, boot_entry(2))
    saves = tmp_path / 'saves'
    update(board, 'COM1', board.image(), [board], save_dir=saves)
    assert chip.app(12) != old[:12] or slot == 'ota_1'
    path = saved.newest(board, saves)
    assert path.read_bytes() == old
    chip.put(0x220000, boot_entry(7))
    saved.undo(board, 'COM1', path, [board])
    assert chip.app(len(old)) == old
    assert chip.flash[0x220000:0x222000] == b'\xff' * 0x2000
    assert chip.flash[0x110000:].startswith(b'eleven members, 26 transactions')


@pytest.mark.parametrize('between', ['no_reset', 'default_reset'])
def test_later_steps_reconnect_the_way_the_board_needs(world, tmp_path, between):
    board, attach = world
    board = replace(board, between=between)
    chip = Chip(board.layout())
    chip.put(0x10000, built(b'old'))
    seen, run = [], chip.esptool

    def watch(board, port, *args, **options):
        seen.append(args[args.index('--before') + 1])
        return run(board, port, *args, **options)
    chip.esptool = watch
    attach(chip)
    update(board, 'COM1', board.image(), [board], save_dir=tmp_path / 'saves')
    saved.undo(board, 'COM1', saved.newest(board, tmp_path / 'saves'), [board])
    # An update and an undo each open with `before`; everything else is `between`.
    assert set(seen) == {'default_reset', between}
    assert seen.count('no_reset') == (len(seen) - 2 if between == 'no_reset' else 0)
    assert chip.flash[0x110000:].startswith(b'eleven members, 26 transactions')


def test_a_half_written_app_does_not_hide_the_last_good_copy(world, tmp_path):
    board, attach = world
    chip = attach(Chip(board.layouts()[1]))
    chip.put(0x10000, built(b'good'))
    saves = tmp_path / 'saves'
    update(board, 'COM1', board.image(), [board], save_dir=saves)
    chip.put(0x10000, built(b'interrupted')[:40] + b'\xff' * 100)
    update(board, 'COM1', board.image(), [board], save_dir=saves)
    assert len(list(saves.iterdir())) == 1
    assert b'good' in saved.newest(board, saves).read_bytes()


def test_a_trial_that_failed_is_not_the_running_app(world):
    layout = world[0].layout()
    entries = lambda a, b: a + b'\xff' * (0x1000 - 32) + b  # noqa: E731
    assert saved.running_slot(layout, b'\xff' * 0x2000) == (0x10000, 0x100000)
    assert saved.running_slot(layout, entries(boot_entry(1), boot_entry(2)))[0] == 0x230000
    assert saved.running_slot(layout, entries(boot_entry(1), boot_entry(2, state=4)))[0] == 0x10000


def test_undo_refuses_other_files_and_boards(world, tmp_path):
    board, attach = world
    attach(Chip(board.layout(), mac='ac:a7:04:2c:29:9c'))
    path = tmp_path / 'app.bin'
    path.write_bytes(b'\xe9 not an app')
    with pytest.raises(SystemExit, match='not a complete'):
        saved.undo(board, 'COM1', path, [board])
    path.write_bytes(built(b'fine'))
    with pytest.raises(SystemExit, match='refusing'):
        saved.undo(board, 'COM1', path, [board])
    with pytest.raises(SystemExit, match='No saved'):
        saved.newest(board, tmp_path)


def move(board, tmp_path, mac=MAC):
    out = board.image().parent
    return relayout.relayout(board, 'COM1', board.image(), out / 'bootloader.bin', out / 'partition-table.bin',
                             tmp_path / 'copies', [board], mac)


@pytest.mark.parametrize('held', [0, 1])
def test_update_writes_only_the_app_on_either_layout(world, held):
    board, attach = world
    chip = attach(Chip(board.layouts()[held]))
    before = bytes(chip.flash)
    update(board, 'COM1', board.image(), [board])
    size = board.image().stat().st_size
    assert chip.app(size) == board.image().read_bytes()
    assert chip.flash[:0x10000] == before[:0x10000] and chip.flash[0x10000 + size:] == before[0x10000 + size:]
    assert ('erase_region' in [c[0] for c in chip.log]) == (held == 0)  # the boot selection exists only in v2
    assert chip.log[-1] == ('write_flash', '0x10000', 'watchdog_reset')


def test_update_boots_the_slot_it_wrote(world):
    board, attach = world
    chip = attach(Chip(board.layout()))
    chip.put(0x220000, b'boot ota_1')
    update(board, 'COM1', board.image(), [board])
    assert chip.flash[0x220000:0x222000] == b'\xff' * 0x2000


def test_the_wrong_board_or_layout_is_never_written(world, tmp_path):
    board, attach = world
    chips = [Chip(board.layout(), mac='ac:a7:04:2c:29:9c'),
             Chip({**board.layout(), 'ledger': (1, 2, 0x110000, 0x80000)})]
    for chip in chips:
        attach(chip)
        with pytest.raises(SystemExit, match='refusing'):
            update(board, 'COM1', board.image(), [board])
        with pytest.raises(SystemExit, match='Nothing was written'):
            move(board, tmp_path)
        assert {c[0] for c in chip.log} == {'read_flash'}


def test_relayout_adds_partitions_and_keeps_the_ledger(world, tmp_path):
    board, attach = world
    chip = attach(Chip(board.layouts()[1]))
    assert move(board, tmp_path, mac='') is False
    assert {c[0] for c in chip.log} == {'read_flash'}, 'a plan must not write'
    assert move(board, tmp_path)
    assert flash.parse_partition_table(bytes(chip.flash[0x8000:0x8C00])) == board.layout()
    assert chip.flash[0x110000:].startswith(b'eleven members, 26 transactions')
    writes = [at for command, at, _ in chip.log if command == 'write_flash']
    assert writes == ['0x0', '0x8000'], 'the partition table must be written last'
    assert chip.log[-1][0] == 'verify_flash' and chip.log[-1][2] == 'watchdog_reset'
    copies = sorted(p.name.split('-')[4] for p in (tmp_path / 'copies').iterdir())
    assert copies == ['ledger', 'nvs']
    assert move(board, tmp_path) is False, 'a second run has nothing to do'


def test_a_pulled_cable_never_costs_data(world, tmp_path):
    board, attach = world
    for step in range(2, 12):
        chip = attach(Chip(board.layouts()[1]))
        chip.fail_at = step
        try:
            move(board, tmp_path)
        except RuntimeError:
            pass
        held = flash.parse_partition_table(bytes(chip.flash[0x8000:0x8C00]))
        assert held in board.layouts()
        assert chip.flash[0x110000:].startswith(b'eleven members, 26 transactions')
        chip.fail_at = None
        move(board, tmp_path)  # running it again completes the job
        assert flash.parse_partition_table(bytes(chip.flash[0x8000:0x8C00])) == board.layout()


@pytest.mark.parametrize('change, message', [
    ({'ledger': (1, 2, 0x120000, 0x100000)}, 'moves, resizes or drops'),
    ({'ledger': (1, 2, 0x110000, 0xF0000)}, 'moves, resizes or drops'),
    ({'ota_1': (0, 0x11, 0x200000, 0x100000)}, 'overlaps'),
    ({'ota_1': (0, 0x11, 0x380000, 0x100000)}, 'does not fit'),
])
def test_layouts_that_would_cost_data_are_refused(world, change, message):
    board, _ = world
    new, old = board.layouts()
    with pytest.raises(ValueError, match=message):
        relayout.added(old, {**new, **change}, board.flash_bytes)


def test_a_dropped_partition_is_refused(world):
    new, old = world[0].layouts()
    del new['ledger']
    with pytest.raises(ValueError, match='drops'):
        relayout.added(old, new, 0x400000)


def test_firmware_from_uncommitted_code_is_refused():
    assert check_source(CLEAN) == 'app 0123456789, framework abcdef0123'
    for data in (b'', b'MFW-SOURCE:0123456789+:abcdef0123;', b'MFW-SOURCE:0123456789:abcdef0123+;',
                 b'MFW-SOURCE:unknown:abcdef0123;'):
        with pytest.raises(ValueError, match='refusing'):
            check_source(data)
        assert check_source(data, allow_uncommitted=True).startswith('WARNING')


def test_the_c6_reports_its_real_mac_second():
    assert chip_mac('MAC: ac:eb:e6:ff:fe:1e:13:40\nBASE MAC: ac:eb:e6:1e:13:40\n') == 'ac:eb:e6:1e:13:40'
    assert chip_mac('MAC: ' + MAC + '\n') == MAC


def test_tables_that_disagree_about_the_app_are_refused(world, tmp_path):
    (tmp_path / 'odd.csv').write_text(V1.replace('0x10000, 0x100000', '0x20000, 0xF0000'))
    with pytest.raises(ValueError, match='disagree'):
        replace(world[0], older_partitions=('odd.csv',)).app_offset()
