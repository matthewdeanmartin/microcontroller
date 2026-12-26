"""The physical board(s) this app runs on, for miniframework's boardsafe.
Replacing a board is a deliberate edit to `mac`.
"""
from pathlib import Path

from boardsafe.boards import Board

ROOT = Path(__file__).resolve().parent

BOARDS = {
    'p4': Board(
        id='p4', name='Waveshare ESP32-P4-WIFI6 (Tsuku)', app='tsukumogami', chip='esp32p4',
        target='riscv32imafc-esp-espidf', flash_size='32MB', bootloader_offset=0x2000,
        hostname='tsuku.local', mac='e8:f6:0a:e8:1d:6e', target_dir='C:/tku',
        binary='tsukumogami', partitions='partitions.csv',
        older_partitions=('partitions-v2.csv',),
        web_dir='', root=ROOT, between='default_reset', cert='tsuku', ca='certs/household-ca.crt'),
}
