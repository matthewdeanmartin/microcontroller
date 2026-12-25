SHELL := bash
.DEFAULT_GOAL := help

APP := apps/housemetrics
TRACKER := apps/issue_tracker
OPS_WEB := apps/ops_web
export TRACKER_HOSTNAME := ops-api
CARGO ?= cargo

# Which physical board (apps/housemetrics/boards.py). Each has its own
# hostname, certificate, build directory and scrape list.
BOARD ?= s2
HOST_s2 := housemetrics
HOST ?= $(HOST_$(BOARD))
export CARGO_TARGET_DIR ?= C:/tmp/mfw-$(BOARD)
export HOUSEMETRICS_BOARD := $(BOARD)
export HOUSEMETRICS_HOSTNAME := $(HOST)
ifneq ($(CONFIG_$(BOARD)),)
export HOUSEMETRICS_CONFIG := $(CONFIG_$(BOARD))
endif

.PHONY: help test test-rust test-tracker run-tracker tracker-ota-drill tracker-relayout ota-key tracker-ota tracker-web tracker-web-dev run-tracker-bundle tracker-certs tracker-firmware tracker-first-install tracker-flash test-web test-tools fixtures check run web web-dev bundle run-bundle certs firmware flash bench

help:
	@printf '%s\n' \
	  'make test        Rust tests (framework + app) and TypeScript decoder tests' \
	  'make check       test + clippy + fmt check + Angular build' \
	  'make run         housemetrics on http://127.0.0.1:8080 (API only)' \
	  'make run-tracker  the issue tracker on http://127.0.0.1:8090 (TRACKER_ADMIN_PASSWORD, TRACKER_DATA)' \
	  'make test-tracker issue tracker tests, clippy and fmt' \
	  'make tracker-web-dev  tracker UI dev server on :4200 (proxies to :8090; TRACKER=https://ops-api.local for the board)' \
	  'make run-tracker-bundle  desktop tracker with its built UI on :8090' \
	  'make tracker-ota      build, sign and send an update to ops-api.local over Wi-Fi' \
	  'make web-dev     Angular dev server on http://localhost:4200 (proxies /api to :8080)' \
	  'make run-bundle  build the Angular app and serve UI + API from :8080' \
	  '' \
	  'make boards      every board of every app, with its address (../../ and sibling repos)' \
	  'Board commands take BOARD=s2 (housemetrics.local); see apps/housemetrics/boards.py' \
	  'make ops-web-firmware  build the separate ops.local Angular host (no flashing)' \
	  'make certs       issue <host>.local certificate from the household CA' \
	  'make firmware    build the firmware (no flashing); TRANSPORT=http|https|http2' \
	  'make flash PORT=COMn CONFIRM_MAC=xx:xx:xx:xx:xx:xx  full-image write; known matching layout only (see DEPLOY_S2.md)' \
	  'make image-check  is the built image this board'"'"'s? (board marker, chip, size; no board)' \
	  'make update PORT=COMn  app-only update: checks chip, MAC, partition table first; keeps NVS' \
	  'make probe ADDRESS=ip  strict live check: TLS, identity, every asset, /ca' \
	  'make bench URL=https://housemetrics.local   connection-mode benchmark (bench/)'

test: test-rust test-web test-tools

test-rust: test-tracker
	cd crates/miniframework && $(CARGO) test
	cd $(APP) && $(CARGO) test

.PHONY: ops-web ops-web-certs ops-web-firmware test-ops-web run-ops-web
ops-web:
	cd web && npx ng build tracker
	node tools/bundle-web.mjs web/dist/tracker/browser $(OPS_WEB)/.embuild/web

ops-web-certs:
	bash tools/certs.sh $(OPS_WEB) ops

ops-web-firmware: ops-web-certs ops-web
	CHIP=esp32s2 FLASH_SIZE=4MB CARGO_TARGET_DIR=C:/tmp/mfw-ui OPS_WEB_BUILD=$(TRACKER_BUILD) \
	  MINIFRAMEWORK_ENV=$(abspath ../../mastomini/mastomini_rs/.env) \
	  bash tools/build-firmware.sh $(OPS_WEB) ops_web-esp32 --features https

test-ops-web: ops-web-certs ops-web
	cd $(OPS_WEB) && $(CARGO) test --features bundled-web && $(CARGO) clippy --all-targets --features bundled-web -- -D warnings && $(CARGO) fmt --check

run-ops-web: ops-web-certs ops-web
	cd $(OPS_WEB) && $(CARGO) run --features bundled-web

# The issue tracker (apps/issue_tracker, for ops-api.local).
test-tracker:
	cd $(TRACKER) && $(CARGO) test && $(CARGO) clippy --all-targets -- -D warnings && $(CARGO) fmt --check

run-tracker:
	cd $(TRACKER) && $(CARGO) run

# ops-api.local: the tracker on the S3 N16R8 DevKitC-1 (apps/issue_tracker/DEPLOY.md).
TRACKER_OUT := C:/tmp/mfw-ops
# The migrated board already has the OTA layout; routine updates use tracker-ota.
TRACKER_MAC := a4:cb:8f:d5:21:88
# First-install inputs must be supplied for a future replacement board.
FACTORY_BACKUP ?=
FACTORY_SHA256 ?=

tracker-certs:
	bash tools/certs.sh $(TRACKER) $(TRACKER_HOSTNAME)

# The tracker's Angular app (web/projects/tracker), built into the firmware.
tracker-web:
	cd web && npx ng build tracker
	node tools/bundle-web.mjs web/dist/tracker/browser $(TRACKER)/.embuild/web

# Angular dev server on :4200 against `make run-tracker` (or TRACKER=https://ops-api.local).
tracker-web-dev:
	cd web && npx ng serve tracker --port 4200

# The desktop tracker serving the built UI too, on :8090.
run-tracker-bundle: tracker-web
	cd $(TRACKER) && $(CARGO) run --features bundled-web

# One stamp per make run: the firmware reports it, the bundle carries it.
ifndef TRACKER_BUILD
TRACKER_BUILD := $(shell bash -c 'plus=; git diff --quiet 2>/dev/null || plus=+; echo "$$(git rev-parse --short HEAD)$$plus-$$(date -u +%Y%m%d%H%M%S)"')
endif
export TRACKER_BUILD

tracker-firmware: tracker-certs tracker-web
	CHIP=esp32s3 FLASH_SIZE=16MB APP_LIMIT=0x300000 CARGO_TARGET_DIR=$(TRACKER_OUT) \
	  MINIFRAMEWORK_ENV=$(abspath ../../mastomini/mastomini_rs/.env) \
	  bash tools/build-firmware.sh $(TRACKER) issue_tracker-esp32

# First install over the factory demo (needs its verified backup).
tracker-first-install:
	@[ -n "$(PORT)" ] || { echo 'Set PORT=COMn' >&2; exit 2; }
	@[ -n "$(FACTORY_BACKUP)" ] && [ -n "$(FACTORY_SHA256)" ] || { echo 'First install requires a board-specific FACTORY_BACKUP and FACTORY_SHA256; the current board is already deployed.' >&2; exit 2; }
	CARGO_TARGET_DIR=$(TRACKER_OUT) bash tools/flash-s3.sh $(TRACKER) issue_tracker-esp32 "$(PORT)" \
	  --confirm-mac $(TRACKER_MAC) --factory-backup $(FACTORY_BACKUP) --factory-sha256 $(FACTORY_SHA256)

# One time, over USB: move ops.local from its first layout (partitions-v1.csv,
# one app slot) to the OTA layout. Keeps NVS (tokens, Wi-Fi); erases otadata
# and the storage partition (it moves), so export issues first.
tracker-relayout:
	@[ -n "$(PORT)" ] || { echo 'Set PORT=COMn' >&2; exit 2; }
	CARGO_TARGET_DIR=$(TRACKER_OUT) bash tools/flash-s3.sh $(TRACKER) issue_tracker-esp32 "$(PORT)" \
	  --confirm-mac $(TRACKER_MAC) --previous-layout $(TRACKER)/partitions-v1.csv

# The household's update signing key (once; never replaced, never printed).
ota-key:
	cd crates/miniframework && $(CARGO) run -q --features ota --example ota_tool -- keygen ../../.local/ota

OTA_TOOL = cd crates/miniframework && $(CARGO) run -q --features ota --example ota_tool --
TRACKER_IMAGE = $(TRACKER_OUT)/xtensa-esp32s3-espidf/release/issue_tracker-esp32.bin
TRACKER_URL ?= https://$(TRACKER_HOSTNAME).local

# Build, sign and send an update to ops-api.local over Wi-Fi (no USB).
tracker-ota: tracker-firmware
	$(OTA_TOOL) bundle --seed ../../.local/ota/ota.seed --app issue_tracker \
	  --board "ISSUE_TRACKER-BOARD:ops:$(TRACKER_HOSTNAME).local;" --chip esp32s3 \
	  --version "0.1.0+$(TRACKER_BUILD)" \
	  $(TRACKER_IMAGE) ../../.local/ota/issue_tracker.mfw
	bash tools/ota-push.sh $(TRACKER_URL) .local/ota/issue_tracker.mfw $(TRACKER)/.env TRACKER_ADMIN_PASSWORD $(TRACKER)/certs/household-ca.crt

# OTA drills: an update that must roll back by itself (DRILL=panic: crashes
# at boot; DRILL=unhealthy: fails its trial minute). Passes when it does.
tracker-ota-drill:
	@case "$(DRILL)" in panic|unhealthy) ;; *) echo 'Set DRILL=panic or DRILL=unhealthy' >&2; exit 2 ;; esac
	TRACKER_DRILL=$(DRILL) "$(MAKE)" tracker-firmware TRACKER_BUILD=$(TRACKER_BUILD)-drill-$(DRILL)
	$(OTA_TOOL) bundle --seed ../../.local/ota/ota.seed --app issue_tracker \
	  --board "ISSUE_TRACKER-BOARD:ops:$(TRACKER_HOSTNAME).local;" --chip esp32s3 \
	  --version "0.1.0+$(TRACKER_BUILD)-drill-$(DRILL)" \
	  $(TRACKER_IMAGE) ../../.local/ota/drill.mfw
	@bash tools/ota-push.sh $(TRACKER_URL) .local/ota/drill.mfw $(TRACKER)/.env TRACKER_ADMIN_PASSWORD $(TRACKER)/certs/household-ca.crt; \
	  code=$$?; if [ $$code -eq 3 ]; then echo "Drill passed: $(DRILL) rolled back by itself."; \
	  else echo "Drill FAILED: expected a rollback (exit 3), got $$code" >&2; exit 1; fi

# Later updates over USB: the same layout only.
tracker-flash:
	@[ -n "$(PORT)" ] || { echo 'Set PORT=COMn' >&2; exit 2; }
	CARGO_TARGET_DIR=$(TRACKER_OUT) bash tools/flash-s3.sh $(TRACKER) issue_tracker-esp32 "$(PORT)" --confirm-mac $(TRACKER_MAC)

# The TypeScript decoders are tested against bytes the Rust encoders wrote.
fixtures:
	cd crates/miniframework && $(CARGO) run -q --example fixtures -- ../../web/projects/miniframework-ng/fixtures

# Deploy safety and probe logic (no board, no serial port).
test-tools:
	cd tools/boardsafe && PYTHONPATH=src uv run --no-project --no-build --with pytest python -m pytest -q

test-web: fixtures
	cd web && npx vitest run

check: test
	cd crates/miniframework && $(CARGO) test --no-default-features --features rate-limit
	cd crates/miniframework && $(CARGO) test --no-default-features --features queue
	cd crates/miniframework && $(CARGO) test --no-default-features --features wifi-setup
	cd crates/miniframework && $(CARGO) test --features rate-limit,queue,wifi-setup,http2,session,pin,records,draw
	cd crates/miniframework && $(CARGO) clippy --all-targets --features rate-limit,queue,wifi-setup,http2,session,pin,records,draw -- -D warnings
	node --check crates/miniframework/src/wifi_setup/setup.js
	cd crates/miniframework-build && $(CARGO) fmt --check && $(CARGO) clippy --all-targets --features fonts -- -D warnings && $(CARGO) test
	cd crates/miniframework && $(CARGO) fmt --check && $(CARGO) clippy --all-targets -- -D warnings
	cd crates/miniframework && $(CARGO) clippy --all-targets --no-default-features -- -D warnings
	cd crates/miniframework && $(CARGO) test --no-default-features
	cd crates/miniframework && $(CARGO) clippy --all-targets --features http2 -- -D warnings
	cd crates/miniframework && $(CARGO) test --features http2
	cd $(APP) && $(CARGO) fmt --check && $(CARGO) clippy --all-targets -- -D warnings
	cd web && npx ng build housemetrics

run:
	cd $(APP) && $(CARGO) run

web-dev:
	cd web && npx ng serve housemetrics

web:
	cd web && npx ng build housemetrics
	node tools/bundle-web.mjs web/dist/housemetrics/browser $(APP)/.embuild/web

run-bundle: web
	cd $(APP) && $(CARGO) run --features bundled-web

certs:
	@[ -n "$(HOST)" ] || { echo 'Unknown BOARD=$(BOARD)' >&2; exit 2; }
	bash tools/certs.sh $(APP) $(HOST)

# Transports: http (plain HTTP only, no TLS code), https (the default, as
# deployed), http2 (HTTP/2 over HTTPS, chosen by the browser with ALPN).
TRANSPORT ?= https
# Wi-Fi settings: the app's own .env first, then the household's.
export MINIFRAMEWORK_ENV ?= $(abspath ../../mastomini/mastomini_rs/.env)
firmware: certs web
	@case "$(TRANSPORT)" in http|https|http2) ;; *) echo 'TRANSPORT must be http, https or http2' >&2; exit 2;; esac
	bash tools/build-firmware.sh $(APP) housemetrics-esp32 $(if $(filter-out http,$(TRANSPORT)),--features $(TRANSPORT))

flash:
	@[ -n "$(PORT)" ] || { echo 'Set PORT=COMn (the S2 in download mode: hold BOOT, tap RST).' >&2; exit 2; }
	@[ -n "$(CONFIRM_MAC)" ] || { echo 'Set CONFIRM_MAC to the intended physical board MAC; see DEPLOY_S2.md.' >&2; exit 2; }
	bash tools/flash.sh $(APP) housemetrics-esp32 "$(PORT)" --confirm-mac "$(CONFIRM_MAC)" $(ARGS)

# image-check, update, relayout and probe, for housemetrics (BOARD=s2). The
# other two apps have the same commands in apps/issue_tracker and apps/ops_web.
MINIFRAMEWORK := .
BOARD_REGISTRY := $(APP)/boards.py
BOARD_LOCAL := .local
include tools/board.mk

.PHONY: boards
# Every household board in every repo beside this one; fails if two apps claim one board.
boards:
	@$(BOARDSAFE) boardsafe-list ../..

.PHONY: test-housemetrics
test-housemetrics:
	cd $(APP) && $(CARGO) test && $(CARGO) fmt --check && $(CARGO) clippy --all-targets -- -D warnings

bench:
	@[ -n "$(URL)" ] || { echo 'Set URL=https://housemetrics.local (or http://...)' >&2; exit 2; }
	cd bench && uv run fmtbench --url "$(URL)" --ca ../$(APP)/certs/household-ca.crt
