# Glust example apps.
#
# Each subdirectory containing a `gleam.toml` is an app built with
# `glust build`. The resulting binary is copied next to the app's sources so
# it can be run directly (e.g. `apps/totp/totp list`).
#
# Usage:
#   make                build every app
#   make totp           build one app
#   make run APP=totp ARGS="list"
#   make clean

REPO_ROOT := $(abspath $(dir $(lastword $(MAKEFILE_LIST)))/..)
THIS_DIR := $(dir $(abspath $(lastword $(MAKEFILE_LIST))))
GLUST := cargo run --quiet -p glust-cli --

APPS := $(notdir $(subst /gleam.toml,,$(wildcard $(THIS_DIR)*/gleam.toml)))

.PHONY: all $(APPS) run clean

all: $(APPS)

$(APPS):
	@echo "== building $@ =="
	cd $(REPO_ROOT) && $(GLUST) build --path apps/$@
	cargo build --quiet --manifest-path $(THIS_DIR)$@/.glust/Cargo.toml
	cp $(THIS_DIR)$@/.glust/target/debug/$@ $(THIS_DIR)$@/$@

# Run an app: make run APP=totp ARGS="code alice@example.com"
run:
	@test -n "$(APP)" || { echo "usage: make run APP=<app> [ARGS=\"...\"]"; exit 1; }
	@test -x $(THIS_DIR)$(APP)/$(APP) || { echo "$(APP)/$(APP) not built; run: make $(APP)"; exit 1; }
	$(THIS_DIR)$(APP)/$(APP) $(ARGS)

clean:
	rm -rf $(foreach app,$(APPS),$(THIS_DIR)$(app)/.glust)
	rm -f $(foreach app,$(APPS),$(THIS_DIR)$(app)/$(app))
