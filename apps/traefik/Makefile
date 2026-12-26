SHELL := bash
.DEFAULT_GOAL := help
PROXY := uv run --no-project --script proxy.py
.PHONY: help install start stop status remove check
help:
	@printf '%s\n' \
	  'make install   Download Traefik, add the firewall rule and start it at sign-in' \
	  '               (LAN=192.168.1.0/24 names the home network; administrator needed once)' \
	  'make status    Does each name reach its app through the proxy?' \
	  'make start | stop | remove' \
	  'make check     Lint'
install:
	$(PROXY) install $(if $(LAN),--lan $(LAN))
start stop status remove:
	$(PROXY) $@
check:
	uvx ruff@0.15.0 check --select E4,E7,E9,F,B,I proxy.py
