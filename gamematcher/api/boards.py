"""The physical board(s) this app runs on, for miniframework's boardsafe.
Replacing a board is a deliberate edit to `mac`.
"""
from pathlib import Path

from boardsafe.boards import Board

ROOT = Path(__file__).resolve().parent

BOARDS = {
    'c6': Board(
        id='c6', name='Waveshare ESP32-C6-LCD-1.47 (game matcher)', app='gamematcher', chip='esp32c6',
        target='riscv32imac-esp-espidf', flash_size='8MB', bootloader_offset=0x0,
        hostname='gamematcher.local', mac='ac:eb:e6:1e:13:40', target_dir='C:/tmp/gmc6',
        binary='gamematcher-c6', partitions='partitions.csv',
        web_dir='.embuild/web', root=ROOT, cert='gamematcher', ca='certs/household-ca.crt'),
}
