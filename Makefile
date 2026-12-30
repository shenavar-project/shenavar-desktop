# Shenavar for the desktop: common tasks. `make` or `make help` lists them.
# There is no CI on every push: run `make ci` before committing. The release workflow
# (.github/workflows/release.yml) runs the same targets before it builds anything.
# The core (rules, adapters, mock, AppCore) is the `core/` submodule, with its own Makefile
# (`make -C core help`); `make ci` runs its checks too.

SHELL := bash
.DEFAULT_GOAL := help

VERSION := $(shell sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
MOCK_PORT ?= 8787
export MOCK_PORT
WASM := wasm32-unknown-unknown
# The window-capture and sound code for the OSes this machine can't run (crates/webshot, crates/sound).
CROSS := --target x86_64-pc-windows-msvc --target aarch64-apple-darwin

.PHONY: help
help: ## List the targets
	@awk 'BEGIN {FS = ":.*## "} /^##@/ {printf "\n%s\n", substr($$0, 5)} /^[a-z0-9-]+:.*## / {printf "  \033[36m%-16s\033[0m %s\n", $$1, $$2}' $(MAKEFILE_LIST)

##@ Setup

.PHONY: deps-linux
deps-linux: ## Install Tauri's system packages (Ubuntu/Debian, needs sudo)
	sudo apt-get install -y pkg-config build-essential libwebkit2gtk-4.1-dev libgtk-3-dev \
		libsoup-3.0-dev librsvg2-dev libayatana-appindicator3-dev libxdo-dev libssl-dev libdbus-1-dev

.PHONY: tools
tools: ## Install the Tauri CLI, Trunk and the wasm target
	rustup target add $(WASM) x86_64-pc-windows-msvc aarch64-apple-darwin
	cargo install --locked tauri-cli trunk

##@ Checks

.PHONY: ci
ci: core-present fmt-check lint test ## Everything CI checks, the core's included
	$(MAKE) -C core ci

.PHONY: core-present
core-present:
	@test -f core/Cargo.toml || { echo "core/ is empty: git submodule update --init"; exit 1; }

.PHONY: fmt
fmt: ## Format all code
	cargo fmt --all

.PHONY: fmt-check
fmt-check: ## Fail if code isn't formatted
	cargo fmt --all --check

.PHONY: lint
lint: ## Clippy on the workspace, the UI for wasm, and webshot and sound for Windows and macOS
	cargo clippy --workspace --all-targets -- -D warnings
	cargo clippy -p ui --target $(WASM) -- -D warnings
	cargo clippy -p webshot -p sound $(CROSS) -- -D warnings

.PHONY: test
test: ## All tests
	cargo test --workspace --no-fail-fast

##@ Assets

# Everything the bundles and the window take, from the one drawing; the phone has its own.
ICON_OUT := $(or $(CARGO_TARGET_DIR),$(CURDIR)/target)/icons
.PHONY: icons
icons: ## The icon files, from app/icons/icon.svg
	cd app && cargo tauri icon icons/icon.svg -o $(ICON_OUT)
	cd $(ICON_OUT) && cp 32x32.png 64x64.png 128x128.png 128x128@2x.png icon.png icon.icns icon.ico $(CURDIR)/app/icons/
	cp $(ICON_OUT)/128x128@2x.png ui/assets/icon.png

##@ Run

.PHONY: mock
mock: ## The core's fake server on 127.0.0.1:8787 (MOCK_PORT=…), sim mode, password demo
	$(MAKE) -C core mock

# The debug binary `make dev` runs, matched by its full path (never the installed app, also named shenavar).
DEV_BIN := $(or $(CARGO_TARGET_DIR),$(CURDIR)/target)/debug/shenavar
DEV_PAT := ^$(DEV_BIN)( |$$)

.PHONY: dev
dev: ## The app in a native window, against the mock (run `make mock` first)
	@# Only one Shenavar runs: a second start just shows the first one's window and exits, which
	@# ends `cargo tauri dev` too. So a dev instance still running (hidden in the tray, or left by
	@# an earlier `make dev`) is stopped first. The pattern is anchored so it can't match this shell.
	@if pids=$$(pgrep -f '$(DEV_PAT)'); then \
		echo "stopping the dev instance still running (pid $$(echo $$pids))"; \
		pkill -f '$(DEV_PAT)'; \
		for _ in $$(seq 50); do pgrep -f '$(DEV_PAT)' >/dev/null || break; sleep 0.1; done; \
		if pgrep -f '$(DEV_PAT)' >/dev/null; then echo "it didn't stop; quit it from the tray" >&2; exit 1; fi; \
	fi
	cd app && cargo tauri dev

.PHONY: run-release
run-release: ## Run the release binary with a throwaway data dir (real server)
	SHENAVAR_DATA_DIR=$$(mktemp -d) ./target/release/shenavar

##@ Build

.PHONY: ui
ui: ## Build the UI into ui/dist
	cd ui && trunk build --release --cargo-profile ui-release

.PHONY: build
build: ## Release app and every bundle for this OS (target/release/bundle)
	cd app && cargo tauri build

.PHONY: deb
deb: ## Only the .deb
	cd app && cargo tauri build --bundles deb

.PHONY: appimage
appimage: ## Only the AppImage
	cd app && cargo tauri build --bundles appimage

.PHONY: clean
clean: ## Remove build output (keeps target/dev-data)
	cargo clean --release
	rm -rf ui/dist

##@ Release

.PHONY: version
version: ## Print the workspace version
	@echo $(VERSION)

.PHONY: tag
tag: ## Tag v$(VERSION) on a clean tree (bump [workspace.package] version first)
	@git diff --quiet && git diff --cached --quiet || { echo "commit your changes first"; exit 1; }
	@! git rev-parse -q --verify "refs/tags/v$(VERSION)" >/dev/null || { echo "v$(VERSION) exists; bump the version"; exit 1; }
	git tag -a "v$(VERSION)" -m "Shenavar $(VERSION)"
	@echo "Now: git push origin v$(VERSION)   (the release workflow checks, builds Windows, macOS and Linux, and drafts the release)"
