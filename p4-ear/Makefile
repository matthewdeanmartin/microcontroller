.PHONY: build probe listen
build:
	bash build.sh

build/ear.bin: main/ear.c main/CMakeLists.txt main/idf_component.yml CMakeLists.txt sdkconfig.defaults
	bash build.sh

probe: build/ear.bin
	python -X utf8 listen.py --probe

listen: build/ear.bin
	python -X utf8 listen.py
