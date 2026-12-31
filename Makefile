# Dokk — top-level developer entry points.
# Local Mac gate: make check (adds swift-lint). Linux self-hosted CI: make check-linux.

CARGO ?= cargo
PYTHON ?= python3
# This Mac lacks the `docker compose` plugin; use the standalone `docker-compose`.
DOCKER_COMPOSE ?= docker-compose

.PHONY: help fmt fmt-check lint test test-db tokens tokens-check version-check icons icons-check contract contract-check contract-types contract-types-check contract-aggregate-check secret-check check check-linux check-linux-fast cli ffi release release-publish release-tag app ios-sim gallery-mac clean citations-check schema-check migration-safety-check deny-check wire-coverage-check comment-check realtime-check file-length-check module-deps-check ui-atomicity-check scaffold-check frozen-check contrast-check ui-tokens-check swift-lint swift-fmt shell-check ci-lint agents-check db-up db-down db-reset db-backup restore-drill server demo server-smoke web-check ci-db-reset ci-linux

help: ## Show this help
	@grep -E '^[a-zA-Z_-]+:.*?## .*$$' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[36m%-14s\033[0m %s\n", $$1, $$2}'

fmt: ## Format all Rust code
	$(CARGO) fmt --all

fmt-check: ## Fail if Rust code is not formatted
	$(CARGO) fmt --all -- --check

lint: ## Clippy across the whole workspace, warnings are errors
	$(CARGO) clippy --workspace --all-targets -- -D warnings

test: ## Run all Rust tests (nextest when installed — compact output; doctests via cargo)
	@if command -v cargo-nextest >/dev/null 2>&1; then \
		$(CARGO) nextest run --workspace --status-level fail --final-status-level slow; \
		$(CARGO) test --doc --workspace; \
	else \
		$(CARGO) test --workspace; \
	fi

test-db: ## dokk-server suite against live Postgres (P0.3 — server lanes must run this; needs db-up)
	DOKK_TEST_DATABASE_URL=postgres://dokk:dokk_dev_pw@localhost:5433/dokk $(CARGO) test -p dokk-server

tokens: ## Regenerate design token outputs (DokkTheme.swift, tokens.css)
	$(PYTHON) scripts/gen-tokens.py

tokens-check: ## Fail if generated token outputs are stale
	$(PYTHON) scripts/gen-tokens.py --check

version-check: ## Fail if version sources drift from Cargo.toml
	$(PYTHON) scripts/version.py check

icons: ## Regenerate Lucide icon catalogs for web and Apple
	$(PYTHON) scripts/gen-icons.py

icons-check: ## Fail if generated icon catalogs are stale
	$(PYTHON) scripts/gen-icons.py --check

contract: ## Regenerate the aggregated OpenAPI contract from per-domain slices
	$(PYTHON) scripts/gen-contract.py

contract-check: ## Lane-safe: validate domain slices (aggregate freshness is main-only, R3)
	$(PYTHON) scripts/gen-contract.py --check-domains

contract-types: ## Regenerate web TS client types from the domain contract slices
	$(PYTHON) scripts/gen-contract-types.py

contract-types-check: ## Fail if generated web TS contract types drift (plus generator self-tests)
	$(PYTHON) scripts/gen-contract-types.py --check --strict-conflicts
	$(PYTHON) -m unittest scripts/test_gen_contract_types.py

contract-aggregate-check: ## Main/integrator only: fail if the generated aggregate is stale
	$(PYTHON) scripts/gen-contract.py --check

secret-check: ## Fail if tracked files contain credential-shaped values (R9)
	./scripts/secret-scan.sh

citations-check: ## Validate contract x-source citations against vendor (skips without vendor)
	$(PYTHON) scripts/check-citations.py

schema-check: ## P2.2: fail if live schema drifts from crates/dokk-server/schema.sql (needs db-up)
	$(PYTHON) scripts/check-schema-snapshot.py

migration-safety-check: ## P2.4: destructive ops in migrations; hard gate once crates/dokk-server/deployed-migration exists
	$(PYTHON) scripts/check-migration-safety.py

deny-check: ## P4.2: cargo-deny supply-chain gate (licenses, advisories, bans)
	./scripts/deny-check.sh

wire-coverage-check: ## R4: every implemented endpoint has a MockTransport wire test
	$(PYTHON) scripts/check-wire-coverage.py

comment-check: ## Comment-density ratchet (TD-1); ARGS="--diff main" for lane scope
	$(PYTHON) scripts/check-comment-density.py $(ARGS)

realtime-check: ## Rules 2/3 realtime grep-checks as a script (retro 2026-12-23)
	$(PYTHON) scripts/check-realtime.py

file-length-check: ## File-length ratchet (Phase R); ARGS="--diff main" for lane scope
	$(PYTHON) scripts/check-file-length.py $(ARGS)

module-deps-check: ## Layer/import direction (Phase R); ARGS="--diff main" for lane scope
	$(PYTHON) scripts/check-module-deps.py $(ARGS)

ui-atomicity-check: ## One public component per Swift UI file (Phase R); ARGS="--diff main"
	$(PYTHON) scripts/check-ui-atomicity.py $(ARGS)

scaffold-check: ## Domain scaffolder self-test (Phase R)
	$(PYTHON) scripts/scaffold-domain.py --check

frozen-check: ## R2 freeze + R1 ownership vs a diff; ARGS="--base main --domain <d>..."
	$(PYTHON) scripts/check-frozen-files.py $(ARGS)

contrast-check: ## WCAG contrast-ratio gate on semantic color pairs
	$(PYTHON) scripts/check-contrast.py

ui-tokens-check: ## Token-usage ratchet: no hardcoded styling outside Theme/
	$(PYTHON) scripts/check-ui-tokens.py $(ARGS)

swift-lint: ## swift-format lint (bundled toolchain; generated code excluded)
	./scripts/swift-lint.sh

swift-fmt: ## Format Swift sources in place (generated code excluded)
	./scripts/swift-lint.sh --fix

shell-check: ## shellcheck all shell scripts
	shellcheck scripts/*.sh scripts/deploy/*.sh

ci-lint: ## actionlint the CI workflows and self-test path, runner, and cargo-env scripts
	actionlint .github/workflows/*.yml
	./scripts/ci-classify.sh --self-test
	./scripts/ci-pick-runners.sh --self-test
	./scripts/ci-runner-lanes.sh --self-test
	./scripts/ci-cargo-env.sh --self-test

agents-check: ## Fail if AGENTS.md cards drift from the tree
	$(PYTHON) scripts/check-agents-docs.py

PLAYWRIGHT_INSTALL_FLAGS ?= --with-deps

web-check: ## Web app gates (Node 22): build + svelte-check + prettier + token/a11y audits
	cd web && npm ci && npx playwright install chromium $(PLAYWRIGHT_INSTALL_FLAGS) && npm run build && npm run check && npm run lint && npm run audit:computed-styles && npm run audit:axe

CHECK_LINUX_FAST = fmt-check tokens-check version-check icons-check contract-check contract-types-check secret-check migration-safety-check wire-coverage-check comment-check realtime-check file-length-check module-deps-check ui-atomicity-check scaffold-check contrast-check ui-tokens-check shell-check agents-check
CHECK_LINUX_GATES = $(CHECK_LINUX_FAST) lint test citations-check

check-linux-fast: $(CHECK_LINUX_FAST) ## Cheap Linux gates: no clippy, tests, or vendor citations

check-linux: $(CHECK_LINUX_GATES) ## Linux gate bundle (make check without swift-lint)

check: check-linux swift-lint ## Full pre-commit gate (what Mac CI / local runs)

ci-db-reset: ## Drop + recreate the CI database named in DOKK_TEST_DATABASE_URL or DOKK_DATABASE_URL
	./scripts/ci-pg-reset.sh

ci-linux: ## Full Linux CI bundle (needs local Postgres URLs; skips Swift/Xcode)
	./scripts/ci-linux.sh

cli: ## Run the Dokk CLI, e.g. make cli -- -- ARGS="models"
	$(CARGO) run -p dokk-cli -- $(ARGS)

db-up: ## Start the dev Postgres (pgvector) container and wait until healthy
	$(DOCKER_COMPOSE) -f docker-compose.dev.yml up -d --wait

db-down: ## Stop the dev Postgres container (keeps the volume)
	$(DOCKER_COMPOSE) -f docker-compose.dev.yml down

db-reset: ## Destroy the dev Postgres volume and recreate (disposable test data)
	$(DOCKER_COMPOSE) -f docker-compose.dev.yml down -v
	$(DOCKER_COMPOSE) -f docker-compose.dev.yml up -d --wait

server: ## Run the owned Dokk server locally (auto-generates a dev JWT secret)
	./scripts/dev-server.sh

demo: ## Boot the Wave 3 demo: dev DB + server + web (Ctrl-C to stop)
	./scripts/demo.sh

db-backup: ## Back up DOKK_DATABASE_URL (default dev DB) to build/backups/
	./scripts/db-backup.sh

restore-drill: ## P2.5: seed -> backup -> restore -> boot -> verify on scratch databases (needs db-up)
	./scripts/restore-drill.sh

server-smoke: db-reset ## Boot the server and run the end-to-end HTTP smoke flow (fresh dev DB)
	./scripts/server-smoke.sh

ffi: ## Build the UniFFI XCFramework for macOS + iOS
	./scripts/build-xcframework.sh

app: ## Build DokkMac.app (auto-runs make ffi if artifacts missing)
	@if [ ! -d apple/Binaries/DokkCore.xcframework ] || [ -z "$$(ls apple/Bindings/*.swift 2>/dev/null)" ]; then \
		$(MAKE) ffi; \
	fi
	./scripts/bundle-mac-app.sh

ios-sim: ## Build DokkiOS-sim.app for iOS simulator (auto-runs make ffi if artifacts missing)
	@if [ ! -d apple/Binaries/DokkCore.xcframework ] || [ -z "$$(ls apple/Bindings/*.swift 2>/dev/null)" ]; then \
		$(MAKE) ffi; \
	fi
	./scripts/bundle-ios-sim.sh

gallery-mac: ## Build and print the DokkGalleryMac SwiftPM binary path
	swift build --package-path apple --product DokkGalleryMac
	@swift build --package-path apple --product DokkGalleryMac --show-bin-path

release: ## Gate + build all platform artifacts in parallel → build/release/v<version>/
	./scripts/release.sh

release-publish: ## Publish local build/release/v<version> artifacts to GitHub Releases (tag must exist)
	./scripts/release/publish.sh $(ARGS)

release-tag: ## Verify + create the annotated v<version> tag on clean main and push it (triggers release.yml)
	./scripts/release/tag.sh

clean: ## Remove build artifacts
	$(CARGO) clean
	rm -rf build/ apple/.build/ apple/Binaries/ apple/Bindings/
