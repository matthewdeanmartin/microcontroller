SHELL := bash
.DEFAULT_GOAL := help
CARGO ?= cargo

.PHONY: help web run test check firmware
help:
	@printf '%s\n' \
	  'make web        build the webmail (npm ci, Angular)' \
	  'make run        mail server on this PC; see README.md for accounts and ports' \
	  'make test       Rust tests' \
	  'make check      the full gate: format, clippy, tests'
	@"$(MAKE)" --no-print-directory board-help

web:
	cd web && npm ci && npm run build

run:
	$(CARGO) run --locked

test:
	$(CARGO) test --locked

check:
	$(CARGO) fmt --check
	$(CARGO) clippy --locked --all-targets -- -D warnings
	$(CARGO) test --locked

# Wi-Fi: HOMEMAIL_SSID and HOMEMAIL_WIFI_PASSWORD, or mastomini_rs/.env.
firmware: web
	bash build-s3.sh

# The same board commands as every other app: image-check, update, relayout, probe.
MINIFRAMEWORK ?= ../../miniframework
BOARD_REGISTRY := boards.py
BOARD ?= s3
BOARD_LOCAL := .local
include $(MINIFRAMEWORK)/tools/board.mk
