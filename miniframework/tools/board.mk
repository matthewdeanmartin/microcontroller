# The same board commands in every app. Before including this file, set:
#   MINIFRAMEWORK   path to microcontroller/miniframework
#   BOARD_REGISTRY  the app's boards.py
#   BOARD           which entry of it
#   BOARD_LOCAL     a git-ignored folder for copies of a board's data
#
# None of these builds anything: run `make firmware` first.
.PHONY: image-check update undo relayout probe boot-log board-help
BOARDSAFE = PYTHONUTF8=1 uv run --quiet --project $(MINIFRAMEWORK)/tools/boardsafe
BOARD_ARGS = --registry $(BOARD_REGISTRY) --board $(BOARD)
BOARD_LOCAL ?= .local
TRIAL_ARGS = $(if $(TRIAL),--allow-uncommitted)

board-help:
	@printf '%s\n' \
	  'Board (BOARD=$(BOARD), see $(BOARD_REGISTRY)). Commit first: builds of uncommitted code are refused (TRIAL=1 allows one).' \
	  'make firmware            build the image; never touches a board' \
	  'make image-check         is the built image right for this board, and from which commits?' \
	  'make update PORT=COMn    install the app only; checks chip, address and layout first; keeps all data (DRY_RUN=1: plan only)' \
	  'make undo PORT=COMn      put back the app the last update replaced (saved on this PC; FILE= picks another)' \
	  'make relayout PORT=COMn  once, if a new layout adds partitions; prints a plan, then needs CONFIRM_MAC=' \
	  'make probe ADDRESS=ip    strict check of the live board against this build' \
	  'make boot-log PORT=COMn  restart the board and show how it boots (ARGS=--no-reset only listens)'

need-port:
	@[ -n "$(PORT)" ] || { echo 'Set PORT=COMn' >&2; exit 2; }

image-check:
	$(BOARDSAFE) boardsafe-image $(BOARD_ARGS) $(TRIAL_ARGS)

update: need-port
	$(BOARDSAFE) boardsafe-update $(BOARD_ARGS) --port "$(PORT)" $(if $(NO_SAVE),,--save-dir $(BOARD_LOCAL)/board-copies) $(TRIAL_ARGS) $(if $(DRY_RUN),--dry-run)

undo: need-port
	$(BOARDSAFE) boardsafe-undo $(BOARD_ARGS) --port "$(PORT)" --save-dir $(BOARD_LOCAL)/board-copies $(if $(FILE),--file "$(FILE)")

relayout: need-port
	$(BOARDSAFE) boardsafe-relayout $(BOARD_ARGS) --port "$(PORT)" --backup-dir $(BOARD_LOCAL)/board-copies --confirm-mac "$(CONFIRM_MAC)" $(TRIAL_ARGS)

probe:
	@[ -n "$(ADDRESS)" ] || { echo 'Set ADDRESS=<board IP or name>' >&2; exit 2; }
	$(BOARDSAFE) boardsafe-probe $(BOARD_ARGS) --address "$(ADDRESS)"

boot-log: need-port
	$(BOARDSAFE) boardsafe-bootlog $(BOARD_ARGS) --port "$(PORT)" $(ARGS)
