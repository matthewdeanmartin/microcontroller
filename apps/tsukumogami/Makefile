SHELL := bash
export PYTHONUTF8 := 1
export SERIAL ?= COM15
.PHONY: help identity build run check ui-test probe pair pair-local revoke arm arm-once lock firmware deploy install trust forget shoji bench
help:
	@printf '%s\n' 'make run       Desktop simulator on 127.0.0.1:3187' 'make pair      Pair a browser or Shoji with tsuku.local' 'make pair-local   Pair the simulator' 'make check     Offline regression and smoke tests' 'make ui-test   Playwright regression in a temporary profile' 'make check-tsuku     Read-only board checks' 'make arm       Save OPENROUTER_API_KEY across reboots' 'make arm-once  Use a temporary key instead' 'make lock      Clear the provider key' 'make revoke    Expire all client sessions' 'make firmware  Compile the ESP32-P4 image' 'make deploy    Update just the app on the identified board'
identity:
	python -X utf8 scripts/identity.py
build: identity
	cargo build --locked
run: build
	./target/debug/tsukumogami.exe
check: build
	cargo fmt --check
	cargo clippy --locked --all-targets -- -D warnings
	cargo test --locked
	TSUKU_SIM=1 python -X utf8 scripts/smoke.py
bench:
	cargo run --locked --example evaluate
ui-test: build
	TSUKU_SIM=1 uv run --with playwright==1.63.0 python -X utf8 scripts/browser_test.py
check-tsuku:
	python -X utf8 scripts/client.py check
trust forget:
	python -X utf8 scripts/client.py $@ "$(HOST)"
pair revoke arm arm-once lock:
	python -X utf8 scripts/client.py $@
shoji:
	SHOJI_SERVICE=https://tsuku.local ../../thumbos/target/desktop/debug/shoji-server.exe --served
pair-local:
	TSUKU_SIM=1 python -X utf8 scripts/client.py pair
firmware:
	bash scripts/firmware.sh --locked
	python -X utf8 scripts/deploy.py --images-only
install: firmware
	python -X utf8 scripts/deploy.py --first-install
deploy: firmware update

.PHONY: ears
ears:
	$(MAKE) -C ../kikimimi ears

# The same board commands as every other app: image-check, update, relayout, probe.
MINIFRAMEWORK ?= ../../miniframework
BOARD_REGISTRY := boards.py
BOARD ?= p4
BOARD_LOCAL := .local
include $(MINIFRAMEWORK)/tools/board.mk
