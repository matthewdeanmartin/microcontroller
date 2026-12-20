"""Installed mail board. Only update the app on this exact chip and layout."""
from pathlib import Path

from boardsafe.boards import Board

BOARDS = {
    "s3": Board(
        id="s3", name="Home Mail N16R8", app="homemail", chip="esp32s3",
        target="xtensa-esp32s3-espidf", flash_size="16MB", bootloader_offset=0,
        hostname="homemail.local", mac="a4:cb:8f:d3:4e:a4", target_dir="C:/tmp/hmail",
        binary="homemail-s3", partitions="partitions.csv", web_dir="web/dist/browser",
        root=Path(__file__).resolve().parent, cert="homemail", ca="certs/household-ca.crt",
    )
}
