SHELL := bash
export PYTHONUTF8 := 1
.PHONY: help build setup install start stop remove status open pair mute unmute hush shoji test check
help:
	@echo "make install   Build, provision and start at Windows sign-in"
	@echo "make open      Open a paired browser on this PC"
	@echo "make pair      One-time code for Shoji or a household browser"
	@echo "make shoji     Open the board-served Shoji panel"
	@echo "make mute / unmute / hush / status / start / stop / remove"
setup:
	pwsh -NoProfile -File ./setup.ps1
build:
	cargo build --release --locked
install: setup build
	pwsh -NoProfile -File ./task.ps1 install
start stop remove:
	pwsh -NoProfile -File ./task.ps1 $@
open pair mute unmute status:
	python -X utf8 client.py $@
hush:
	python -X utf8 client.py stop
shoji:
	python -X utf8 client.py pair
	SHOJI_SERVICE=https://127.0.0.1:9443 ../../thumbos/target/desktop/debug/shoji-server.exe --served
test:
	cargo test --locked
check:
	python -X utf8 check.py
