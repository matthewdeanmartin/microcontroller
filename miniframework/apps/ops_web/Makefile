# The same commands as every other app. The work is done by ../../Makefile.
SHELL := bash
.DEFAULT_GOAL := help
FRAMEWORK := "$(MAKE)" --no-print-directory -C ../..

.PHONY: help check run firmware
help:
	@printf '%s\n' \
	  'make check      the full gate' \
	  'make run        run it on this PC'
	@"$(MAKE)" --no-print-directory board-help

check:
	$(FRAMEWORK) test-ops-web

run:
	$(FRAMEWORK) run-ops-web

firmware:
	$(FRAMEWORK) ops-web-firmware

MINIFRAMEWORK ?= ../..
BOARD_REGISTRY := boards.py
BOARD ?= s2
BOARD_LOCAL := .local
include $(MINIFRAMEWORK)/tools/board.mk
