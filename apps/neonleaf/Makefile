SHELL := bash
export PYTHONUTF8 := 1
ifneq ($(SERIAL),)
export SERIAL
endif
.PHONY: help build run check ui-test firmware deploy pair pair-local probe shoji
help:
	@echo "make honya-wifi   Home Wi-Fi · make honya-direct   Reader hotspot"
	@echo "make honya    Open Honya · bookstore and backups over USB"
	@printf '%s\n' 'make run      Windows simulator at http://127.0.0.1:3188/' 'make pair-local    Simulator pairing code' 'make check    Rust and browser tests' 'make pair     Reader pairing code' 'make revoke   Forget all paired clients' 'make shoji    Launch Shoji' 'make check-reader  Check over HTTPS' 'make usb      Check over USB' 'make clock    Show clock and sync time over USB' 'make sync     Set the offline clock over USB' 'make send BOOK="path/to/book.txt"   Load text over USB' 'make deploy   Guarded S3 app update'
build:
	python -X utf8 scripts/identity.py
	cargo build --locked
run: build
	./target/debug/neonleaf.exe
check: build ui-test
	cargo fmt --check
	cargo clippy --locked --all-targets -- -D warnings
	cargo test --locked
ui-test: build
	NEONLEAF_SIM=1 uv run --with playwright==1.63.0 python -X utf8 scripts/test_ui.py
pair-local:
	NEONLEAF_SIM=1 python -X utf8 scripts/client.py pair
.PHONY: usb send clock sync
clock sync:
	python -X utf8 scripts/usb.py --$@
usb:
	python -X utf8 scripts/usb.py
send:
	@test -n "$(BOOK)" || { echo 'make send BOOK="path/to/book.txt"'; exit 1; }
	python -X utf8 scripts/usb.py "$(BOOK)"
.PHONY: revoke
check-reader pair revoke:
	python -X utf8 scripts/client.py $(if $(filter check-reader,$@),probe,$@)
shoji:
	SHOJI_SERVICE=https://neonleaf.local ../../thumbos/target/desktop/debug/shoji-server.exe --served
firmware:
	bash scripts/firmware.sh --locked
	python -X utf8 scripts/images.py
deploy: firmware update

HONYA = uv run --with readability-lxml==0.8.4.1 --with lxml_html_clean --with charset-normalizer --with pyserial==3.5 python -X utf8 scripts/honya.py
.PHONY: honya open honya-wifi honya-direct
honya:
	$(HONYA)
open:
	$(HONYA) --open
honya-wifi:
	$(HONYA) --wifi
honya-direct:
	$(HONYA) --direct

# The same board commands as every other app: image-check, update, relayout, probe.
MINIFRAMEWORK ?= ../../miniframework
BOARD_REGISTRY := boards.py
BOARD ?= s3
BOARD_LOCAL := .local
include $(MINIFRAMEWORK)/tools/board.mk
