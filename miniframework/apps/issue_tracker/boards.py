"""The household's issue tracker board (ops-api.local), for tools/boardsafe
(image checks, application-only updates and live probes). Replacing the
board is a deliberate edit to `mac`.

ops-api.local is the ESP32-S3 N16R8 DevKitC-1, migrated from the Waveshare
screen board on 2026-10-31; see DEPLOY.md for the verified source backup.
"""
from pathlib import Path

from boardsafe.boards import Board

ROOT = Path(__file__).resolve().parent

BOARDS = {
    'ops': Board(
        id='ops', name='ESP32-S3 N16R8 DevKitC-1 (issue tracker, ops-api.local)', app='issue_tracker',
        chip='esp32s3', target='xtensa-esp32s3-espidf', flash_size='16MB', bootloader_offset=0x0,
        hostname='ops-api.local', mac='a4:cb:8f:d5:21:88', target_dir='C:/tmp/mfw-ops',
        binary='issue_tracker-esp32', partitions='partitions.csv', web_dir='.embuild/web',
        root=ROOT, before='default_reset', cert='ops-api', ca='certs/household-ca.crt'),
}
