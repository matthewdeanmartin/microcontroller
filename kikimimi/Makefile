SHELL := bash
export PYTHONUTF8 := 1
.PHONY: ears build check status hardware-check update setup-gmail gmail
ears:
	python -X utf8 ears.py
build:
	$(MAKE) -C ../tsukumogami firmware
check:
	python -X utf8 -m unittest -v test_bridge.py
	cmd.exe /d /c test.cmd
hardware-check:
	python -X utf8 ears.py check
status:
	python -X utf8 ears.py status
update: build
	python -X utf8 ../tsukumogami/scripts/deploy.py
setup-gmail:
	python -X utf8 ears.py setup-gmail
gmail:
	python -X utf8 ears.py --gmail
