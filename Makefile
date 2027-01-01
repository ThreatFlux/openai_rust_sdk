# ThreatFlux Rust Project Makefile
# Standardized build, test, and development commands for openai_rust_sdk.

CARGO ?= cargo
RUST_MSRV ?= 1.97.1
RUST_TOOLCHAIN ?= 1.101.0

DOCKER_IMAGE ?= openai-rust-sdk
DOCKER_TAG ?= latest
GITHUB_OWNER ?= $(shell git config --get remote.origin.url | sed -E 's#(git@github.com:|https://github.com/)##; s#/.+##' | tr '[:upper:]' '[:lower:]')
DOCKER_REGISTRY ?= ghcr.io/$(if $(GITHUB_OWNER),$(GITHUB_OWNER),local)
BINARY_NAME ?= openai_rust_sdk
BINARY_PACKAGE ?=
CLI_NAME ?= openai-rust-sdk
SBOM_MANIFEST_PATH ?= Cargo.toml
PUBLISH_PACKAGES ?= openai_rust_sdk

CLIPPY_FLAGS := -D warnings \
	-D clippy::all \
	-D clippy::pedantic \
	-D clippy::nursery \
	-D clippy::cargo \
	-A clippy::multiple_crate_versions \
	-A clippy::module_name_repetitions \
	-A clippy::missing_errors_doc \
	-A clippy::missing_panics_doc \
	-A clippy::must_use_candidate

RED := \033[0;31m
GREEN := \033[0;32m
YELLOW := \033[0;33m
BLUE := \033[0;34m
CYAN := \033[0;36m
NC := \033[0m

.DEFAULT_GOAL := help

.PHONY: help
help: ## Display this help message
	@echo "$(CYAN)OpenAI Rust SDK - Available Commands$(NC)"
	@echo ""
	@echo "$(YELLOW)Toolchain:$(NC)"
	@echo "  Rust MSRV:      $(GREEN)$(RUST_MSRV)$(NC)"
	@echo "  Rust toolchain: $(GREEN)$(RUST_TOOLCHAIN)$(NC)"
	@echo ""
	@echo "$(YELLOW)Quick Start:$(NC)"
	@echo "  $(GREEN)make dev-setup$(NC)       Install all development tools"
	@echo "  $(GREEN)make template-check$(NC)  Validate bootstrap placeholders"
	@echo "  $(GREEN)make ci$(NC)              Run all CI checks locally"
	@echo ""
	@grep -E '^[a-zA-Z_-]+:.*?## .*$$' $(MAKEFILE_LIST) | sort | \
		awk 'BEGIN {FS = ":.*?## "}; {printf "  $(GREEN)%-18s$(NC) %s\n", $$1, $$2}'

.PHONY: dev-setup
dev-setup: ## Install development tools
	@echo "$(CYAN)Installing development tools...$(NC)"
	@rustup toolchain install $(RUST_TOOLCHAIN) --profile minimal
	@rustup component add rustfmt clippy llvm-tools-preview
	@cargo install cargo-llvm-cov --locked --version 0.9.4
	@cargo install cargo-audit --locked --version 0.23.0
	@cargo install cargo-deny --locked --version 0.22.3
	@cargo install cargo-cyclonedx --locked --version 0.5.10
	@cargo install cargo-hack --locked --version 0.6.48
	@python3 -m pip install --user pre-commit==4.7.0
	@echo "$(GREEN)Development tools installed!$(NC)"

.PHONY: setup-dev
setup-dev: dev-setup ## Alias: install development tools

.PHONY: install-hooks
install-hooks: ## Install git hooks
	@echo "$(CYAN)Installing git hooks...$(NC)"
	@hook_dir="$$(git rev-parse --git-path hooks)"; \
		mkdir -p "$$hook_dir"; \
		printf '#!/bin/sh\nmake pre-commit\n' > "$$hook_dir/pre-commit"; \
		chmod +x "$$hook_dir/pre-commit"
	@echo "$(GREEN)Git hooks installed!$(NC)"

.PHONY: build
build: ## Build the project (debug)
	@echo "$(CYAN)Building project...$(NC)"
	@$(CARGO) build --locked --all-features
	@echo "$(GREEN)Build completed!$(NC)"

.PHONY: build-release
build-release: ## Build the project (release)
	@echo "$(CYAN)Building release...$(NC)"
	@if [ -n "$(BINARY_PACKAGE)" ]; then \
		$(CARGO) build --locked --release -p $(BINARY_PACKAGE) --bin $(BINARY_NAME) --all-features; \
	else \
		$(CARGO) build --locked --release --bin $(BINARY_NAME) --all-features || $(CARGO) build --release --all-features; \
	fi
	@echo "$(GREEN)Release build completed!$(NC)"

.PHONY: check
check: ## Check compilation without building
	@echo "$(CYAN)Checking compilation...$(NC)"
	@$(CARGO) check --locked --all-features --all-targets

.PHONY: fmt
fmt: ## Format code
	@echo "$(CYAN)Formatting code...$(NC)"
	@$(CARGO) fmt --all
	@echo "$(GREEN)Formatting completed!$(NC)"

.PHONY: fmt-check
fmt-check: ## Check code formatting
	@echo "$(CYAN)Checking code format...$(NC)"
	@$(CARGO) fmt --all -- --check
	@echo "$(GREEN)Format check passed!$(NC)"

.PHONY: lint
lint: ## Run clippy linter
	@echo "$(CYAN)Running clippy...$(NC)"
	@$(CARGO) clippy --locked --all-features --all-targets -- -D warnings
	@echo "$(GREEN)Linting passed!$(NC)"

.PHONY: lint-strict
lint-strict: ## Run clippy with strict flags
	@echo "$(CYAN)Running strict clippy...$(NC)"
	@$(CARGO) clippy --locked --all-features --all-targets -- $(CLIPPY_FLAGS)
	@echo "$(GREEN)Strict linting passed!$(NC)"

.PHONY: lint-fix
lint-fix: ## Run clippy and apply fixes
	@echo "$(CYAN)Applying clippy fixes...$(NC)"
	@$(CARGO) clippy --locked --all-features --all-targets --fix --allow-dirty --allow-staged -- -D warnings
	@echo "$(GREEN)Fixes applied!$(NC)"

.PHONY: test
test: ## Run all tests
	@echo "$(CYAN)Running tests...$(NC)"
	@$(CARGO) test --locked --all-features
	@$(CARGO) test --locked --all-features --examples
	@echo "$(GREEN)Tests passed!$(NC)"

.PHONY: test-verbose
test-verbose: ## Run tests with output
	@echo "$(CYAN)Running tests (verbose)...$(NC)"
	@$(CARGO) test --locked --all-features -- --nocapture

.PHONY: test-doc
test-doc: ## Run documentation tests
	@echo "$(CYAN)Running doc tests...$(NC)"
	@$(CARGO) test --locked --doc --all-features
	@echo "$(GREEN)Doc tests passed!$(NC)"

.PHONY: test-features
test-features: ## Test feature combinations
	@echo "$(CYAN)Testing feature combinations...$(NC)"
	@echo "$(BLUE)  No default features...$(NC)"
	@$(CARGO) check --locked --workspace --no-default-features
	@echo "$(BLUE)  All features...$(NC)"
	@$(CARGO) check --locked --workspace --all-features
	@echo "$(BLUE)  Default features only...$(NC)"
	@$(CARGO) check --locked --workspace
	@echo "$(GREEN)Feature checks passed!$(NC)"

.PHONY: feature-check
feature-check: test-features ## Alias: test feature combinations

.PHONY: test-features-full
test-features-full: ## Test full feature powerset
	@echo "$(CYAN)Testing full feature powerset...$(NC)"
	@cargo hack check --workspace --feature-powerset --no-dev-deps
	@echo "$(GREEN)Feature powerset passed!$(NC)"

.PHONY: coverage
coverage: ## Generate code coverage report
	@echo "$(CYAN)Generating coverage...$(NC)"
	@cargo llvm-cov --all-features --workspace --lcov --output-path lcov.info
	@echo "$(GREEN)Coverage report: lcov.info$(NC)"

.PHONY: coverage-html
coverage-html: ## Generate HTML coverage report
	@echo "$(CYAN)Generating HTML coverage...$(NC)"
	@cargo llvm-cov --all-features --workspace --html
	@echo "$(GREEN)Report: target/llvm-cov/html/index.html$(NC)"

.PHONY: coverage-summary
coverage-summary: ## Show coverage summary
	@echo "$(CYAN)Coverage summary:$(NC)"
	@cargo llvm-cov --all-features --workspace --summary-only

.PHONY: yara-security-check
yara-security-check: ## Verify the optional YARA-X dependency graph and advisory policies
	@python3 scripts/check_yara_security.py

.PHONY: audit
audit: yara-security-check ## Run security audit
	@echo "$(CYAN)Running security audit...$(NC)"
	@status=0; \
		cargo audit || status=1; \
		cargo audit --file fuzz/Cargo.lock || status=1; \
		exit $$status
	@echo "$(GREEN)Security audit passed!$(NC)"

.PHONY: deny
deny: yara-security-check ## Check licenses and advisories
	@echo "$(CYAN)Running cargo-deny...$(NC)"
	@cargo deny check
	@echo "$(GREEN)Deny checks passed!$(NC)"

.PHONY: sbom
sbom: ## Generate a CycloneDX SBOM
	@echo "$(CYAN)Generating SBOM...$(NC)"
	@mkdir -p sbom
	@rm -f sbom/*.json
	@cargo cyclonedx --manifest-path $(SBOM_MANIFEST_PATH) --all-features --format json --spec-version 1.5 --override-filename $(BINARY_NAME)-sbom
	@find . -maxdepth 4 -name '$(BINARY_NAME)-sbom.json' -exec mv {} sbom/ \;
	@echo "$(GREEN)SBOM written to sbom/$(BINARY_NAME)-sbom.json$(NC)"

.PHONY: security
security: audit deny ## Run all security checks
	@echo "$(GREEN)All security checks passed!$(NC)"

.PHONY: docs
docs: ## Build documentation
	@echo "$(CYAN)Building documentation...$(NC)"
	@RUSTDOCFLAGS="-D warnings" $(CARGO) doc --locked --all-features --no-deps
	@echo "$(GREEN)Documentation built!$(NC)"

.PHONY: docs-open
docs-open: ## Build and open documentation
	@$(CARGO) doc --locked --all-features --no-deps --open

.PHONY: bench
bench: ## Run benchmarks
	@echo "$(CYAN)Running benchmarks...$(NC)"
	@$(CARGO) bench --locked --all-features

.PHONY: bench-check
bench-check: ## Check benchmarks compile
	@echo "$(CYAN)Checking benchmarks...$(NC)"
	@$(CARGO) bench --locked --all-features --no-run
	@echo "$(GREEN)Benchmarks compile!$(NC)"

.PHONY: msrv
msrv: ## Check minimum supported Rust version
	@echo "$(CYAN)Checking MSRV ($(RUST_MSRV))...$(NC)"
	@rustup toolchain install $(RUST_MSRV) --profile minimal
	@rustup run $(RUST_MSRV) cargo check --locked --workspace --all-features
	@echo "$(GREEN)MSRV check passed!$(NC)"

.PHONY: docker-build
docker-build: ## Build Docker image
	@echo "$(CYAN)Building Docker image...$(NC)"
	@docker build \
		--build-arg BINARY_NAME=$(BINARY_NAME) \
		--build-arg BINARY_PACKAGE=$(BINARY_PACKAGE) \
		--build-arg CLI_NAME=$(CLI_NAME) \
		--build-arg SBOM_MANIFEST_PATH=$(SBOM_MANIFEST_PATH) \
		-t $(DOCKER_REGISTRY)/$(DOCKER_IMAGE):$(DOCKER_TAG) .
	@echo "$(GREEN)Docker image built: $(DOCKER_REGISTRY)/$(DOCKER_IMAGE):$(DOCKER_TAG)$(NC)"

.PHONY: docker-push
docker-push: ## Push Docker image to registry
	@echo "$(CYAN)Pushing Docker image...$(NC)"
	@docker push $(DOCKER_REGISTRY)/$(DOCKER_IMAGE):$(DOCKER_TAG)
	@echo "$(GREEN)Docker image pushed!$(NC)"

.PHONY: docs-check
docs-check: ## Validate README and documentation contracts
	@echo "$(CYAN)Checking documentation contracts...$(NC)"
	@python3 scripts/check_docs.py
	@echo "$(GREEN)Documentation checks passed!$(NC)"

.PHONY: package-check
package-check: ## Validate the crates.io package contents
	@echo "$(CYAN)Checking Cargo package contents...$(NC)"
	@python3 scripts/check_package.py
	@echo "$(GREEN)Cargo package contents are clean!$(NC)"

.PHONY: pre-commit
pre-commit: fmt-check lint test-doc docs-check ## Pre-commit checks

.PHONY: template-check
template-check: ## Fail if template placeholders are still present
	@echo "$(CYAN)Checking for template placeholders...$(NC)"
	@python3 scripts/check_template_placeholders.py
	@echo "$(GREEN)No unresolved template placeholders found!$(NC)"

.PHONY: ci
ci: template-check docs-check package-check fmt-check lint test test-features docs security ## Full CI checks

.PHONY: ci-quick
ci-quick: template-check fmt-check lint check ## Quick CI checks

.PHONY: ci-local
ci-local: ci ## Alias: run local CI checks

.PHONY: ci-local-coverage
ci-local-coverage: fmt-check lint coverage-summary docs build ## Alias: run local CI checks with coverage

.PHONY: all
all: ci coverage bench-check ## Full validation suite

.PHONY: release-check
release-check: package-check ## Check release readiness
	@echo "$(CYAN)Checking release readiness...$(NC)"
	@$(CARGO) check --locked --all-features
	@$(CARGO) test --locked --all-features
	@$(CARGO) clippy --locked --all-features --all-targets -- -D warnings
	@python3 scripts/check_template_placeholders.py
	@echo "$(GREEN)Release readiness checks passed!$(NC)"

.PHONY: test-api
test-api: ## Test selected API modules
	@echo "$(CYAN)Testing API modules...$(NC)"
	@cargo test --test assistants_api_tests
	@cargo test --test vector_stores_tests
	@cargo test --test threads_api_tests
	@cargo test --test fine_tuning_api_tests
	@cargo test --test runs_api_tests
	@cargo test --test files_unit_tests
	@cargo test --test gpt5_api_tests
	@cargo test --test batch_api_tests
	@cargo test --test streaming_api_tests

.PHONY: test-openai
test-openai: ## Test OpenAI API integration when OPENAI_API_KEY is set
	@echo "$(CYAN)Testing OpenAI API integration...$(NC)"
	@if [ -z "$$OPENAI_API_KEY" ]; then \
		echo "$(YELLOW)OPENAI_API_KEY not set. Skipping integration tests.$(NC)"; \
	else \
		cargo test --test openai_live_test -- --nocapture; \
	fi

.PHONY: api-coverage
api-coverage: ## Show API implementation coverage
	@echo "$(CYAN)API coverage is maintained in docs/api-coverage.md.$(NC)"
	@echo "$(GREEN)Open the dated matrix for supported, partial, legacy, and missing surfaces.$(NC)"

.PHONY: stats
stats: ## Show project statistics
	@echo "$(CYAN)Project Statistics$(NC)"
	@echo ""
	@echo "$(BLUE)Rust files:$(NC)"
	@printf "  - Source: %s\n" "$$(find src -type f -name '*.rs' | wc -l | tr -d ' ')"
	@printf "  - Integration tests: %s\n" "$$(find tests -type f -name '*.rs' | wc -l | tr -d ' ')"
	@printf "  - Examples: %s\n" "$$(find examples -type f -name '*.rs' | wc -l | tr -d ' ')"
	@echo ""
	@echo "Run 'cargo test -- --list' for the current test inventory."
	@echo "See docs/api-coverage.md for the dated API coverage matrix."

.PHONY: clean
clean: ## Clean build artifacts
	@echo "$(CYAN)Cleaning artifacts...$(NC)"
	@$(CARGO) clean
	@rm -rf lcov.info coverage coverage.json sbom dist
	@echo "$(GREEN)Cleaned!$(NC)"

.PHONY: debug-vars
debug-vars: ## Show Makefile variables
	@echo "$(CYAN)Makefile Variables:$(NC)"
	@echo "RUST_MSRV: $(RUST_MSRV)"
	@echo "RUST_TOOLCHAIN: $(RUST_TOOLCHAIN)"
	@echo "DOCKER_IMAGE: $(DOCKER_IMAGE)"
	@echo "DOCKER_TAG: $(DOCKER_TAG)"
	@echo "DOCKER_REGISTRY: $(DOCKER_REGISTRY)"
	@echo "BINARY_NAME: $(BINARY_NAME)"
	@echo "CLI_NAME: $(CLI_NAME)"

.PHONY: f l t b c
f: fmt   ## Alias: format
l: lint  ## Alias: lint
t: test  ## Alias: test
b: build ## Alias: build
c: check ## Alias: check
