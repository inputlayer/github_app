# Makefile for github_app
# Used by CI/CD workflows and local development

.PHONY: help
help: ## Show this help message
	@echo "Available targets:"
	@grep -E '^[a-zA-Z_-]+:.*?## .*$$' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*?## "}; {printf "  \033[36m%-20s\033[0m %s\n", $$1, $$2}'

# ============================================================================
# CI Targets (used by GitHub Actions)
# ============================================================================

.PHONY: ci-lint
ci-lint: ## Run clippy linting for CI (strict mode)
	cargo clippy --all-targets --all-features -- -D warnings

.PHONY: ci-test
ci-test: ## Run tests for CI with all features
	cargo test --all-features

.PHONY: ci-security
ci-security: ## Run security audit (requires cargo-audit)
	cargo audit

# ============================================================================
# Development Targets
# ============================================================================

.PHONY: test
test: ## Run tests
	cargo test --all-features

.PHONY: lint
lint: ## Run clippy linting
	cargo clippy --all-targets --all-features

.PHONY: fmt
fmt: ## Format code
	cargo fmt --all

.PHONY: fmt-check
fmt-check: ## Check code formatting
	cargo fmt --all -- --check

.PHONY: check
check: ## Run cargo check
	cargo check --all-targets --all-features

.PHONY: build
build: ## Build the library
	cargo build --all-features

.PHONY: doc
doc: ## Build and open documentation
	cargo doc --no-deps --all-features --open

.PHONY: clean
clean: ## Clean build artifacts
	cargo clean
	rm -rf certs/

# ============================================================================
# Publishing
# ============================================================================

.PHONY: publish-check
publish-check: ## Check if package can be published (dry-run)
	cargo publish --dry-run --allow-dirty

.PHONY: publish
publish: ## Publish to crates.io
	cargo publish

# ============================================================================
# Convenience Targets
# ============================================================================

.PHONY: pre-commit
pre-commit: fmt-check lint test ## Run pre-commit checks (format, lint, test)
	@echo "✅ All pre-commit checks passed!"
