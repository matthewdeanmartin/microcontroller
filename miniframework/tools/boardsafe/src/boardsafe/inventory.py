"""Every board of every app: which app runs on which physical board.

Usage: boardsafe-list DIR   (searches DIR for ``boards.py`` registries)

Fails when two registries claim the same board: after a board moves to
another app, its old registry entry could still install over the new one.
"""
from __future__ import annotations

import argparse
import os
from pathlib import Path

from .boards import Board, load

SKIP = {'node_modules', 'target', 'dist', 'build', 'site-packages', 'venv'}


def registries(root: Path) -> list[Path]:
    found = []
    for folder, children, files in os.walk(root):
        depth = len(Path(folder).relative_to(root).parts)
        children[:] = [] if depth >= 5 else sorted(c for c in children if c not in SKIP and not c.startswith('.'))
        if 'boards.py' in files:
            path = Path(folder) / 'boards.py'
            if 'BOARDS = {' in path.read_text(encoding='utf-8'):
                found.append(path)
    return found


def duplicates(boards: list[Board]) -> list[str]:
    owners: dict[str, list[Board]] = {}
    for board in boards:
        if board.mac:
            owners.setdefault(board.mac.lower(), []).append(board)
    return [f"{mac} is claimed by {' and '.join(f'{b.app}/{b.id}' for b in claim)}"
            for mac, claim in owners.items() if len(claim) > 1]


def main(argv: list[str] | None = None) -> None:
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('root', type=Path)
    args = parser.parse_args(argv)
    root = args.root.resolve()
    boards = []
    for path in registries(root):
        for board in load(path).values():
            boards.append(board)
            print(f"{board.app:<15} {board.id:<10} {board.chip:<8} {board.hostname:<24} "
                  f"{board.mac or '(no board)':<18} {path.relative_to(root).as_posix()}")
    problems = duplicates(boards)
    if problems:
        raise SystemExit('\n'.join(problems))


if __name__ == '__main__':
    main()
