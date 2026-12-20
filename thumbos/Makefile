SHELL := bash
.DEFAULT_GOAL := help
export PYTHONUTF8 := 1
# The board build chooses a separate short absolute directory in firmware/build.sh.
export CARGO_TARGET_DIR ?= target/desktop
export SHOJI_PORT ?= 3110
export BOARD_PORT ?= 3111
export SERIAL ?= COM4
HOUSE_APPS := party bots mail town map find album signal neighborhood clock thermograph doctor timer power
.PHONY: $(HOUSE_APPS) contracts desktop-screens inspector reuse-bench usb-info direct-on direct-off direct-status cleanup lan-bench notepad monitor temperature settings shell cli devices transfers media-sync-usb media-sync-public media-public wifi wifi-bridge stream-test help run web sim classic build check test firmware deploy board bridge storage metrics house documents-test manager desktop native-manager sre media media-sync media-serve media-info storage-bench heap-test
help:
	@printf '%s\n' 'make run      Classic + simulator (reuse an existing simulator)' \
	 'make usb-info  Identify Chonkster USB transport without opening it' \
	 'make direct-on / direct-off / direct-status   Control Chonkster Wi-Fi over USB' \
	 'make inspector  Launch the SDK sample app' \
	 'make reuse-bench  Short HTTPS reuse and heap comparison' \
	 'make cleanup   Review revisions and interrupted transfers' \
	 'make notepad   Edit UTF-8 notes on Chonkster' \
	 'make monitor   Inspect memory, storage and uptime' \
	 'make temperature  Watch the P4 die temperature' \
	 'make settings  Configure utilities and File Manager style' \
	 'make shell     Open the Bash-like command window' \
	 'make cli       Build Git Bash CLI (./shoji help)' \
	 'make devices   Approve or revoke paired browsers' \
	 'make transfers Open Transfer Manager' \
	 'make media-sync-public-usb  Sync only MEDIA_DIR/Public via USB' \
	 'make media-sync-usb  Sync restricted videos via the dedicated serial adapter' \
	 'make wifi     Classic + encrypted Wi-Fi bridge on port 3113' \
	 'make wifi-bridge   Wi-Fi bridge without opening a desktop' \
	 'make stream-test   Check concurrent HTTPS streams and interrupted reads' \
	 'make lan-bench  Compare encrypted Shoji and direct REST on Wi-Fi' \
	 'make storage-bench  Compare REST and Shoji on a running P4 bridge' \
	 'make heap-test  Measure P4 memory during HTTPS streaming (requires bridge)' \
	 'make media    Stream from Chonkster and open the browser player' \
	 'make media-sync  Sync top-level videos into the restricted matt library' \
	 'make media-sync-public  Sync only MEDIA_DIR/Public for the viewer account' \
	 'make media-public  Browse public videos only' \
	 'make media-info Show the direct HTTPS address and certificate fingerprint' \
	 'make media-serve Start the private player without opening a browser' \
	 'make native-manager  Open the native multi-window launcher' \
	 'make manager  Open Fusuma desktop (also make desktop)' \
	 'make bots / town / mail / party    Launch a household app directly' \
	 'make sre      Open SRE Monitor (operator sign-in)' \
	 'make house    Open File Manager, Documents and HouseMetrics' \
	 'make metrics  Open the read-only HouseMetrics monitor' \
	 'make storage  Open remoteStorage Documents over HTTPS' \
	 'make web      Browser-only simulator' 'make sim      Simulator in foreground' \
	 'make classic  Connect Classic to SHOJI_PORT (default 3110)' \
	 'make test     Rust tests' 'make check    Format, lint, and test' \
	 'make firmware Build Chonkster P4 firmware' \
	 'make deploy   Update this P4 only, preserve its data partition' \
	 'make board    Classic + P4 USB bridge (SERIAL=COM4 BOARD_PORT=3111)' \
	 'make bridge   USB bridge only on BOARD_PORT'
wifi:
	@bash scripts/run.sh wifi
wifi-bridge:
	SHOJI_PORT=$(or $(WIFI_PORT),3113) cargo run --locked --bin shoji-bridge -- --wifi
stream-test:
	node tests/stream-stress.cjs
contracts:
	@bash tests/contracts.sh
desktop-screens:
	@bash tests/desktop.sh
usb-info direct-on direct-off direct-status:
	cargo run --locked --quiet --bin shoji-link -- $@
reuse-bench:
	node tests/lan-reuse.cjs
lan-bench:
	node tests/lan-bench.cjs
storage-bench:
	node tests/storage.cjs
heap-test:
	node tests/heap.cjs
media-sync-public-usb media-sync-usb media-public media-sync-public media media-sync media-serve media-info:
	@bash scripts/media.sh $@
house:
	@bash scripts/run.sh metrics & monitor=$$!; bash scripts/run.sh storage & docs=$$!; bash scripts/run.sh board; wait $$docs; wait $$monitor
cli:
	cargo build --locked --bin shoji
$(HOUSE_APPS) run web board storage metrics manager desktop native-manager sre devices transfers notepad monitor temperature settings shell cleanup inspector:
	@bash scripts/run.sh $@
sim:
	cargo run --locked --no-default-features --bin thumbos-sim
classic:
	cargo run --locked --bin shoji-server
build:
	cargo build --locked
test:
	cargo test --locked
documents-test:
	"$(MAKE)" -C ../../remotestorage build CARGO_TARGET_DIR=target
	python -X utf8 tests/documents.py
check:
	cargo fmt --check
	cargo clippy --locked --all-targets -- -D warnings
	cargo test --locked
firmware:
	bash firmware/build.sh --locked
deploy: firmware
	python -X utf8 scripts/deploy.py
bridge:
	SHOJI_PORT=$(BOARD_PORT) cargo run --locked --no-default-features --bin shoji-bridge -- $(SERIAL)
