# mailbox: every command lives here. CI runs the same `make check`.
SHELL := /bin/bash
.DEFAULT_GOAL := help
export WRANGLER_SEND_METRICS := false

URL ?= http://127.0.0.1:8788

.PHONY: help install check fmt fmt-check lint typecheck types types-check test coverage deploy-check audit
.PHONY: dev-vars dev smoke keys cf-login secret deploy tail clean

help:
	@echo "mailbox targets"
	@echo "  make install       npm ci"
	@echo "  make check         Format, types, lint, tests with coverage, dry-run deploy"
	@echo "  make fmt           Format with prettier"
	@echo "  make test          Tests without coverage"
	@echo "  make types         Regenerate worker-configuration.d.ts after editing wrangler.toml"
	@echo "  make audit         npm audit (high+) on runtime dependencies"
	@echo "  make dev           Run on 127.0.0.1:8788 with throwaway keys (.dev.vars)"
	@echo "  make smoke URL=... Send, collect and answer one message (needs BOX_KEYS for a remote URL)"
	@echo "  make keys BOXES='party nanacoin'   Print new box keys"
	@echo "  make cf-login / secret / deploy / tail   Cloudflare. deploy publishes to your account"

install:
	npm ci
check: fmt-check types-check typecheck lint coverage deploy-check
fmt:
	npm run fmt
fmt-check:
	npm run fmt:check
lint:
	npm run lint
typecheck:
	npm run typecheck
types:
	npm run types:generate
types-check:
	npm run types:check
test:
	npm test
coverage:
	npm run test:coverage
deploy-check:
	npm run deploy:check
audit:
	npm audit --omit=dev --audit-level=high

dev-vars:
	@if [ -f .dev.vars ]; then echo "dev-vars: keeping .dev.vars"; else \
	  { echo "BOX_KEYS='$$(node scripts/keys.mjs new party nanacoin smoke)'"; \
	    echo "ALLOWED_ORIGINS=http://localhost:4200,http://127.0.0.1:4200"; } > .dev.vars; \
	  echo "dev-vars: wrote .dev.vars"; fi
dev: dev-vars
	npm run dev
# Local keys come from .dev.vars unless BOX_KEYS is already set.
smoke:
	@if [ -z "$$BOX_KEYS" ]; then set -a; . ./.dev.vars; set +a; fi; node scripts/smoke.mjs $(URL)

BOXES ?= party nanacoin smoke
keys:
	@node scripts/keys.mjs new $(BOXES)
cf-login:
	npx wrangler login
secret:
	npx wrangler secret put BOX_KEYS
deploy: check
	npx wrangler deploy
tail:
	npx wrangler tail
clean:
	rm -rf coverage .wrangler/deploy-check
