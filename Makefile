DOCS := docs
REQS := reqs
STAGING := .strictdoc-export
STRICTDOC ?= strictdoc

.PHONY: help pages serve clean requirements-html build run test test-verbose test-doc test-coverage lint lint-fix format fmt-check check qualified

.DEFAULT_GOAL := pages

help:
	@echo "pages              Publish docs/ for GitHub Pages and export requirements HTML when sources exist"
	@echo "requirements-html  Export reqs/ into docs/requirements/ when .sdoc sources exist"
	@echo "serve              Serve docs/ at http://127.0.0.1:8000"
	@echo "clean              Remove .strictdoc-export/ and docs/requirements/"
	@echo "STRICTDOC selects the StrictDoc executable (default: strictdoc on PATH)."
	@echo "This repository does not create a project-local virtualenv."
	@echo "GitHub Pages: deploy from the branch /docs folder. docs/.nojekyll keeps _static served."
	@echo "build              cargo build"
	@echo "run                Run the start-and-stop example"
	@echo "test               cargo test"
	@echo "test-verbose       cargo test with output"
	@echo "test-doc           cargo test --doc"
	@echo "test-coverage      cargo tarpaulin HTML report in coverage/"
	@echo "lint               cargo clippy -D warnings"
	@echo "lint-fix           cargo clippy --fix"
	@echo "format             cargo fmt"
	@echo "fmt-check          cargo fmt --check"
	@echo "check              cargo check"
	@echo "qualified          cargo build without verification hooks"

pages: $(DOCS)/index.html requirements-html
	mkdir -p $(DOCS)
	: > $(DOCS)/.nojekyll

requirements-html:
	@if [ ! -d $(REQS) ] || ! find $(REQS) -name '*.sdoc' -print -quit | grep -q .; then \
		echo "No StrictDoc sources in $(REQS)/; leaving $(DOCS)/requirements/ unchanged."; \
		exit 0; \
	fi; \
	command -v $(STRICTDOC) >/dev/null 2>&1 || { echo "strictdoc is not on PATH. Set STRICTDOC to an existing StrictDoc executable. This repository does not create a project-local virtualenv."; exit 1; }; \
	mkdir -p $(STAGING); \
	$(STRICTDOC) export --output-dir $(STAGING) $(REQS) --formats html --project-title OxideRTOS; \
	rm -rf $(DOCS)/requirements; \
	mkdir -p $(DOCS)/requirements; \
	cp -a $(STAGING)/html/. $(DOCS)/requirements/

serve: pages
	python3 -m http.server 8000 --directory $(DOCS)

clean:
	rm -rf $(STAGING) $(DOCS)/requirements

build:
	cargo build

run:
	cargo run --example start_and_stop

test:
	cargo test

test-verbose:
	cargo test -- --nocapture

test-doc:
	cargo test --doc

test-coverage:
	cargo tarpaulin --out Html --output-dir coverage

lint:
	cargo clippy --all-targets --all-features -- -D warnings

lint-fix:
	cargo clippy --fix --allow-dirty --allow-staged --all-targets --all-features

format: rustfmt.toml
	cargo fmt

fmt-check: rustfmt.toml
	cargo fmt --check

check:
	cargo check --all-targets --all-features

qualified:
	cargo build --no-default-features --features qualified
