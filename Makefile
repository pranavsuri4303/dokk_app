# Dokk — top-level developer entry points.
# CI runs: make check

CARGO ?= cargo
PYTHON ?= python3

.PHONY: help fmt fmt-check lint test tokens tokens-check contract contract-check secret-check check cli ffi release app ios-sim clean

help: ## Show this help
	@grep -E '^[a-zA-Z_-]+:.*?## .*$$' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[36m%-14s\033[0m %s\n", $$1, $$2}'

fmt: ## Format all Rust code
	$(CARGO) fmt --all

fmt-check: ## Fail if Rust code is not formatted
	$(CARGO) fmt --all -- --check

lint: ## Clippy across the whole workspace, warnings are errors
	$(CARGO) clippy --workspace --all-targets -- -D warnings

test: ## Run all Rust tests
	$(CARGO) test --workspace

tokens: ## Regenerate design token outputs (DokkTheme.swift, tokens.css)
	$(PYTHON) scripts/gen-tokens.py

tokens-check: ## Fail if generated token outputs are stale
	$(PYTHON) scripts/gen-tokens.py --check

contract: ## Regenerate the aggregated OpenAPI contract from per-domain slices
	$(PYTHON) scripts/gen-contract.py

contract-check: ## Fail if the generated contract is stale
	$(PYTHON) scripts/gen-contract.py --check

secret-check: ## Fail if tracked files contain credential-shaped values (R9)
	./scripts/secret-scan.sh

check: fmt-check lint test tokens-check contract-check secret-check ## Full pre-commit gate (what CI runs)

cli: ## Run the Dokk CLI, e.g. make cli -- -- ARGS="models"
	$(CARGO) run -p dokk-cli -- $(ARGS)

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

release: ## Gate + build all platform artifacts in parallel → build/release/v<version>/
	./scripts/release.sh

clean: ## Remove build artifacts
	$(CARGO) clean
	rm -rf build/ apple/.build/ apple/Binaries/ apple/Bindings/
