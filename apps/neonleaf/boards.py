"""The physical board(s) this app runs on, for miniframework's boardsafe.
Replacing a board is a deliberate edit to `mac`.
"""
from pathlib import Path

from boardsafe.boards import Board

ROOT = Path(__file__).resolve().parent

BOARDS = {
    's3': Board(
        id='s3', name='Waveshare ESP32-S3-Touch-LCD-2 (reader)', app='neonleaf', chip='esp32s3',
        target='xtensa-esp32s3-espidf', flash_size='16MB', bootloader_offset=0x0,
        hostname='neonleaf.local', mac='28:84:85:88:ce:28', target_dir='C:/tmp/nl',
        binary='neonleaf', partitions='partitions.csv',
        web_dir='', root=ROOT, cert='neonleaf', ca='certs/household-ca.crt'),
}
