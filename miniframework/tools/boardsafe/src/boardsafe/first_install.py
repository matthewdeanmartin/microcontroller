"""Offline, fail-closed partition gate for tools/flash.sh."""
import argparse
import hashlib
from pathlib import Path

from .flash import parse_partition_table


def checked_table(data: bytes) -> dict:
    if len(data) < 0xC00 or len(data) % 32:
        raise ValueError('Short or misaligned partition table')
    for at in range(0, 0xC00, 32):
        row = data[at:at + 32]
        if row[:2] == b'\xeb\xeb':
            if row[:16] != b'\xeb\xeb' + b'\xff' * 14 or row[16:] != hashlib.md5(data[:at]).digest():
                raise ValueError('Partition table checksum mismatch')
            break
        if row == b'\xff' * 32:
            break
    else:
        raise ValueError('Unterminated partition table')
    return parse_partition_table(data)


def factory_table(backup: bytes, sha256: str) -> bytes:
    """The partition table inside a verified full-flash factory backup.

    A first install over a vendor's demo is allowed only when the board's
    table is byte for byte the one in a backup whose SHA-256 is on record:
    the demo can be put back exactly, so replacing it loses nothing.
    """
    if hashlib.sha256(backup).hexdigest() != sha256.lower():
        raise ValueError('Factory backup SHA-256 does not match the recorded one')
    if len(backup) < 0x8000 + 0xC00:
        raise ValueError('Factory backup is too short to hold a partition table')
    return backup[0x8000:0x8000 + 0xC00]


def verify(existing: bytes, expected: bytes, replace_nanacoin: bool = False,
           factory: bytes | None = None, previous: bytes | None = None) -> str:
    """``'same'`` (an update of this layout), ``'factory'`` (a first install
    over the backed-up vendor demo) or ``'relayout'`` (the board holds
    exactly ``previous``, this app's own earlier table); anything else raises."""
    found = checked_table(existing)
    wanted = checked_table(expected)
    if previous is not None and found != wanted:
        if existing[:0xC00] != previous[:0xC00]:
            raise ValueError('The board does not hold the previous layout this re-layout starts from; refusing.')
        if 'ledger' in found:
            raise ValueError('A ledger is never re-laid out by this path.')
        return 'relayout'
    if factory is not None and found != wanted:
        if existing[:0xC00] != factory[:0xC00]:
            raise ValueError('The board does not hold the backed-up factory layout; refusing to overwrite it.')
        if 'ledger' in found:
            raise ValueError('A factory layout with a NanaCoin ledger is not a vendor demo.')
        return 'factory'
    if 'ledger' in found:
        if not replace_nanacoin:
            raise ValueError('NanaCoin ledger present; explicit --replace-nanacoin required.')
        # A migration needs its own reviewed layout, not just a label match.
        if found != wanted:
            raise ValueError('Ledger layout differs; use a separately reviewed migration.')
    if found != wanted:
        raise ValueError('Unknown partition layout; refusing to overwrite it.')
    return 'same'


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('existing', type=Path)
    parser.add_argument('expected', type=Path)
    parser.add_argument('--replace-nanacoin', action='store_true')
    parser.add_argument('--factory-backup', type=Path,
                        help='full-flash backup of the vendor demo now on the board')
    parser.add_argument('--factory-sha256', help="that backup's recorded SHA-256")
    parser.add_argument('--previous', type=Path,
                        help="this app's earlier partition table (.bin), for a one-time re-layout")
    args = parser.parse_args()
    try:
        factory = None
        if args.factory_backup or args.factory_sha256:
            if not (args.factory_backup and args.factory_sha256):
                raise ValueError('--factory-backup and --factory-sha256 go together')
            factory = factory_table(args.factory_backup.read_bytes(), args.factory_sha256)
        previous = args.previous.read_bytes() if args.previous else None
        kind = verify(args.existing.read_bytes(), args.expected.read_bytes(), args.replace_nanacoin, factory, previous)
    except (ValueError, OSError) as error:
        raise SystemExit(f'{error} Nothing was written.') from None
    # The flash script reads this word.
    print(kind)


if __name__ == '__main__':
    main()
