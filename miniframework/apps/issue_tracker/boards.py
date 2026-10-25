"""The household's issue tracker board (ops.local), for tools/boardsafe
(image checks, application-only updates and live probes). Replacing the
board is a deliberate edit to `mac`.

For now ops.local is the Waveshare ESP32-S3-Touch-LCD-2 (temporary home,
see microcontroller/BOARD_SKILL_ESP32_S3_TOUCH_LCD_2.md); a P4 replaces it.
"""
from pathlib import Path

from boardsafe.boards import Board

ROOT = Path(__file__).resolve().parent

BOARDS = {
    'ops': Board(
        id='ops', name='ESP32-S3-Touch-LCD-2 (issue tracker, ops.local)', app='issue_tracker',
        chip='esp32s3', target='xtensa-esp32s3-espidf', flash_size='16MB', bootloader_offset=0x0,
        hostname='ops.local', mac='28:84:85:88:ce:28', target_dir='C:/tmp/mfw-ops',
        binary='issue_tracker-esp32', partitions='partitions.csv', web_dir='',
        root=ROOT, before='default_reset', cert='ops', ca='certs/household-ca.crt'),
}
