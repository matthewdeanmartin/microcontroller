"""The former collector S2, repurposed as the ops.local Angular host."""
from pathlib import Path
from boardsafe.boards import Board

BOARDS = {
    's2': Board(
        id='s2', name='ESP32-S2 Mini (ops Angular frontend)', app='ops_web',
        chip='esp32s2', target='xtensa-esp32s2-espidf', flash_size='4MB',
        bootloader_offset=0x1000, hostname='ops.local', mac='80:65:99:f0:7b:68',
        target_dir='C:/tmp/mfw-ui', binary='ops_web-esp32', partitions='partitions.csv',
        web_dir='.embuild/web', root=Path(__file__).resolve().parent,
        before='no_reset', cert='ops', ca='certs/household-ca.crt'),
}
