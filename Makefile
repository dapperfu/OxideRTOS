DOCS := docs
REQS := reqs
STAGING := .strictdoc-export
STRICTDOC ?= strictdoc

.PHONY: help pages serve clean requirements-html build run test test-verbose test-doc test-coverage lint lint-fix format fmt-check check qualified devkit flash hil-build hil-flash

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
	@echo "devkit             development VLE archive, ELF, and Intel HEX for the DEVKIT-MPC5744P"
	@echo "flash              program that HEX with OpenSDA"
	@echo "hil-build          HIL case image UID=<TEST_CASE_UID> [CONFIG=qualified]"
	@echo "hil-flash          program the HIL HEX for UID=<TEST_CASE_UID>"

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

# Development build for the DEVKIT-MPC5744P (e200z4251n3, VLE).
# @relation(SRS-ENV-001)
# @relation(SRS-RES-003)
# powerpc-unknown-eabi-clang is a development compiler. It needs qualification
# before it is used on a certification build. This target is not that build.
# `make qualified` does not invoke it.
# The image is $(DEVKIT_OUT)/devkit-mpc5744p.elf and the Intel HEX beside it.
# Cargo also links a Book E example while emitting bitcode. That file is
# removed so it is not the image. `make flash` programs the HEX with OpenSDA.
# That programmer is a development tool. `make qualified` does not invoke it.
E200_BIN := /opt/e200-toolchain/bin
E200_CLANG := $(E200_BIN)/powerpc-unknown-eabi-clang
E200_LLC := $(E200_BIN)/powerpc-unknown-eabi-llc
E200_OPT := $(E200_BIN)/powerpc-unknown-eabi-opt
E200_AR := $(E200_BIN)/powerpc-unknown-eabi-llvm-ar
E200_NM := $(E200_BIN)/powerpc-unknown-eabi-llvm-nm
E200_OBJDUMP := $(E200_BIN)/powerpc-unknown-eabi-llvm-objdump
E200_OBJCOPY := $(E200_BIN)/powerpc-unknown-eabi-llvm-objcopy
# PATH, then the e200 toolchain bin, then the NXP OpenSDA tree.
OPENSDA ?= $(shell if command -v opensda >/dev/null 2>&1; then command -v opensda; elif test -x /opt/e200-toolchain/bin/opensda; then echo /opt/e200-toolchain/bin/opensda; else echo /opt/nxp/opensda/bin/opensda; fi)
# Optional. When empty, flash picks a free local port and starts its own server.
# A fixed port is used only when you set OPENSDA_PORT.
OPENSDA_PORT ?=
DEVKIT_JSON := targets/powerpc-mpc5744p-none-eabi.json
DEVKIT_TRIPLE := powerpc-mpc5744p-none-eabi
CARGO_TARGET_DIR ?= target
DEVKIT_RELEASE := $(CARGO_TARGET_DIR)/$(DEVKIT_TRIPLE)/release
DEVKIT_OUT := $(DEVKIT_RELEASE)/devkit

devkit:
	RUSTFLAGS="-C save-temps=yes -C linker=$(E200_BIN)/powerpc-unknown-eabi-ld.lld" cargo +nightly build -Z build-std=core,compiler_builtins -Z build-std-features=compiler-builtins-mem -Z json-target-spec --release --target $(DEVKIT_JSON) --no-default-features --features qualified
	mkdir -p $(DEVKIT_OUT)
	$(E200_CLANG) --target=powerpc-unknown-eabi -mcpu=e200z4251n3 -mvle -c src/port_e200.s -o $(DEVKIT_OUT)/port_e200.o
	find $(DEVKIT_OUT) -name 'mod-*.o' -delete
	set -e; \
	i=0; \
	: > $(DEVKIT_OUT)/bitcode.list; \
	for crate_dir in $(DEVKIT_RELEASE)/build/*/; do \
		latest=""; \
		hashes=$$(find "$$crate_dir" -mindepth 1 -maxdepth 1 -type d -printf '%T@ %p\n' | sort -n | cut -d ' ' -f2-); \
		for hash_dir in $$hashes; do \
			if find "$$hash_dir/out" -type f -name '*.rcgu.bc' 2>/dev/null | grep -v devkit_mpc5744p | grep -q rcgu.bc; then \
				latest="$$hash_dir"; \
			fi; \
		done; \
		if [ -n "$$latest" ]; then \
			find "$$latest/out" -type f -name '*.rcgu.bc' | grep -v devkit_mpc5744p >> $(DEVKIT_OUT)/bitcode.list; \
		fi; \
	done; \
	while IFS= read -r bc; do \
		$(E200_OPT) -S "$$bc" -o $(DEVKIT_OUT)/mod.ll; \
		sed -e 's/"target-cpu"="generic"/"target-cpu"="e200z4251n3"/g' \
			-e 's/"target-features"="-altivec/"target-features"="+vle,+efpu2,-altivec/g' \
			$(DEVKIT_OUT)/mod.ll > $(DEVKIT_OUT)/mod-vle.ll; \
		$(E200_LLC) -mtriple=powerpc-unknown-unknown-eabi -mcpu=e200z4251n3 -mattr=+vle,+efpu2,-altivec -filetype=obj $(DEVKIT_OUT)/mod-vle.ll -o $(DEVKIT_OUT)/mod-$$i.o; \
		i=$$((i + 1)); \
	done < $(DEVKIT_OUT)/bitcode.list; \
	$(E200_AR) rcs $(DEVKIT_OUT)/liboxide_rtos.a $(DEVKIT_OUT)/port_e200.o $(DEVKIT_OUT)/mod-*.o; \
	$(E200_NM) $(DEVKIT_OUT)/liboxide_rtos.a | grep -q ' T oxide_context_switch'; \
	$(E200_OBJDUMP) -d $(DEVKIT_OUT)/port_e200.o | grep -q se_blr; \
	$(E200_OBJDUMP) -d $(DEVKIT_OUT)/mod-0.o | grep -q e_stwu; \
	echo "devkit archive $(DEVKIT_OUT)/liboxide_rtos.a"
	RUSTFLAGS="-C save-temps=yes -C linker=$(E200_BIN)/powerpc-unknown-eabi-ld.lld -C link-arg=--unresolved-symbols=ignore-all" cargo +nightly rustc --example devkit_mpc5744p -Z build-std=core,compiler_builtins -Z build-std-features=compiler-builtins-mem -Z json-target-spec --release --target $(DEVKIT_JSON) --no-default-features --features qualified -- --emit=llvm-bc
	set -e; \
	example_bc=$$(find $(DEVKIT_RELEASE)/build -type f -name 'devkit_mpc5744p.devkit_mpc5744p.*rcgu.bc' -printf '%T@ %p\n' | sort -n | tail -n 1 | cut -d ' ' -f2-); \
	test -n "$$example_bc"; \
	$(E200_OPT) -S "$$example_bc" -o $(DEVKIT_OUT)/example.ll; \
	sed -e 's/"target-cpu"="generic"/"target-cpu"="e200z4251n3"/g' \
		-e 's/"target-features"="-altivec/"target-features"="+vle,+efpu2,-altivec/g' \
		$(DEVKIT_OUT)/example.ll > $(DEVKIT_OUT)/example-vle.ll; \
	$(E200_LLC) -mtriple=powerpc-unknown-unknown-eabi -mcpu=e200z4251n3 -mattr=+vle,+efpu2,-altivec -filetype=obj $(DEVKIT_OUT)/example-vle.ll -o $(DEVKIT_OUT)/example.o; \
	$(E200_CLANG) --target=powerpc-unknown-eabi -mcpu=e200z4251n3 -mvle -c examples/devkit_mpc5744p_boot.s -o $(DEVKIT_OUT)/devkit_boot.o; \
	$(E200_CLANG) --target=powerpc-unknown-eabi -mcpu=e200z4251n3 -mvle -mhard-float -nostdlib -ffreestanding -Wl,--gc-sections -T targets/devkit-mpc5744p.ld $(DEVKIT_OUT)/devkit_boot.o $(DEVKIT_OUT)/example.o $(DEVKIT_OUT)/liboxide_rtos.a -o $(DEVKIT_OUT)/devkit-mpc5744p.elf; \
	$(E200_OBJDUMP) -d --disassemble-symbols=_start $(DEVKIT_OUT)/devkit-mpc5744p.elf | grep -q e_stwu; \
	$(E200_NM) $(DEVKIT_OUT)/devkit-mpc5744p.elf | grep -q ' T oxide_on_tick'; \
	$(E200_NM) $(DEVKIT_OUT)/devkit-mpc5744p.elf | grep -q ' T xTaskDelayUntil'; \
	$(E200_OBJCOPY) -O ihex $(DEVKIT_OUT)/devkit-mpc5744p.elf $(DEVKIT_OUT)/devkit-mpc5744p.hex; \
	grep -q ':08000000015A0000' $(DEVKIT_OUT)/devkit-mpc5744p.hex; \
	rm -f $(DEVKIT_RELEASE)/examples/devkit_mpc5744p; \
	find $(DEVKIT_RELEASE)/build -type f -name devkit_mpc5744p -delete; \
	echo "devkit image $(DEVKIT_OUT)/devkit-mpc5744p.elf"; \
	echo "devkit hex $(DEVKIT_OUT)/devkit-mpc5744p.hex"

# Program the development HEX. OpenSDA erases the whole flash module.
# The programmer treats any listener on its port as a GDB server, so flash
# uses a free port unless OPENSDA_PORT is set, and that starts opensda-server.
flash: devkit
	test -x "$(OPENSDA)"
	port="$(OPENSDA_PORT)"; \
	if [ -z "$$port" ]; then \
		port=$$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1]); s.close()'); \
	fi; \
	"$(OPENSDA)" flash --port "$$port" $(DEVKIT_OUT)/devkit-mpc5744p.hex

# Development HIL images for the DEVKIT-MPC5744P.
# powerpc-unknown-eabi-clang and OpenSDA are development tools. They need
# qualification before use on a certification build. These targets are not
# that build. `make qualified` does not invoke them.
#
# Usage:
#   make hil-build UID=STD-TIME-001
#   make hil-flash UID=STD-TIME-001
# CONFIG=qualified is the only supported Rust image config in v1.
CONFIG ?= qualified
UID ?=

HIL_EXAMPLE :=
ifeq ($(UID),STD-TIME-001)
HIL_EXAMPLE := hil_std_time_001
endif

hil-build:
	@if [ -z "$(UID)" ]; then echo "hil-build requires UID=<TEST_CASE_UID>"; exit 1; fi
	@if [ -z "$(HIL_EXAMPLE)" ]; then echo "unknown HIL UID=$(UID)"; exit 1; fi
	@if [ "$(CONFIG)" != "qualified" ]; then echo "hil-build CONFIG=$(CONFIG) is not wired; use CONFIG=qualified"; exit 1; fi
	RUSTFLAGS="-C save-temps=yes -C linker=$(E200_BIN)/powerpc-unknown-eabi-ld.lld" cargo +nightly build -Z build-std=core,compiler_builtins -Z build-std-features=compiler-builtins-mem -Z json-target-spec --release --target $(DEVKIT_JSON) --no-default-features --features qualified
	mkdir -p $(DEVKIT_OUT)
	$(E200_CLANG) --target=powerpc-unknown-eabi -mcpu=e200z4251n3 -mvle -c src/port_e200.s -o $(DEVKIT_OUT)/port_e200.o
	find $(DEVKIT_OUT) -name 'mod-*.o' -delete
	set -e; \
	i=0; \
	: > $(DEVKIT_OUT)/bitcode.list; \
	for crate_dir in $(DEVKIT_RELEASE)/build/*/; do \
		latest=""; \
		hashes=$$(find "$$crate_dir" -mindepth 1 -maxdepth 1 -type d -printf '%T@ %p\n' | sort -n | cut -d ' ' -f2-); \
		for hash_dir in $$hashes; do \
			if find "$$hash_dir/out" -type f -name '*.rcgu.bc' 2>/dev/null | grep -v hil_ | grep -v devkit_mpc5744p | grep -q rcgu.bc; then \
				latest="$$hash_dir"; \
			fi; \
		done; \
		if [ -n "$$latest" ]; then \
			find "$$latest/out" -type f -name '*.rcgu.bc' | grep -v hil_ | grep -v devkit_mpc5744p >> $(DEVKIT_OUT)/bitcode.list; \
		fi; \
	done; \
	while IFS= read -r bc; do \
		$(E200_OPT) -S "$$bc" -o $(DEVKIT_OUT)/mod.ll; \
		sed -e 's/"target-cpu"="generic"/"target-cpu"="e200z4251n3"/g' \
			-e 's/"target-features"="-altivec/"target-features"="+vle,+efpu2,-altivec/g' \
			$(DEVKIT_OUT)/mod.ll > $(DEVKIT_OUT)/mod-vle.ll; \
		$(E200_LLC) -mtriple=powerpc-unknown-unknown-eabi -mcpu=e200z4251n3 -mattr=+vle,+efpu2,-altivec -filetype=obj $(DEVKIT_OUT)/mod-vle.ll -o $(DEVKIT_OUT)/mod-$$i.o; \
		i=$$((i + 1)); \
	done < $(DEVKIT_OUT)/bitcode.list; \
	$(E200_AR) rcs $(DEVKIT_OUT)/liboxide_rtos.a $(DEVKIT_OUT)/port_e200.o $(DEVKIT_OUT)/mod-*.o; \
	$(E200_NM) $(DEVKIT_OUT)/liboxide_rtos.a | grep -q ' T oxide_context_switch'; \
	echo "hil archive $(DEVKIT_OUT)/liboxide_rtos.a"
	RUSTFLAGS="-C save-temps=yes -C linker=$(E200_BIN)/powerpc-unknown-eabi-ld.lld -C link-arg=--unresolved-symbols=ignore-all" cargo +nightly rustc --example $(HIL_EXAMPLE) -Z build-std=core,compiler_builtins -Z build-std-features=compiler-builtins-mem -Z json-target-spec --release --target $(DEVKIT_JSON) --no-default-features --features qualified -- --emit=llvm-bc
	set -e; \
	example_bc=$$(find $(DEVKIT_RELEASE)/build -type f -name '$(HIL_EXAMPLE).$(HIL_EXAMPLE).*rcgu.bc' -printf '%T@ %p\n' | sort -n | tail -n 1 | cut -d ' ' -f2-); \
	test -n "$$example_bc"; \
	$(E200_OPT) -S "$$example_bc" -o $(DEVKIT_OUT)/hil_case.ll; \
	sed -e 's/"target-cpu"="generic"/"target-cpu"="e200z4251n3"/g' \
		-e 's/"target-features"="-altivec/"target-features"="+vle,+efpu2,-altivec/g' \
		$(DEVKIT_OUT)/hil_case.ll > $(DEVKIT_OUT)/hil_case-vle.ll; \
	$(E200_LLC) -mtriple=powerpc-unknown-unknown-eabi -mcpu=e200z4251n3 -mattr=+vle,+efpu2,-altivec -filetype=obj $(DEVKIT_OUT)/hil_case-vle.ll -o $(DEVKIT_OUT)/hil_case.o; \
	$(E200_CLANG) --target=powerpc-unknown-eabi -mcpu=e200z4251n3 -mvle -c examples/devkit_mpc5744p_boot.s -o $(DEVKIT_OUT)/devkit_boot.o; \
	$(E200_CLANG) --target=powerpc-unknown-eabi -mcpu=e200z4251n3 -mvle -mhard-float -nostdlib -ffreestanding -Wl,--gc-sections -T targets/devkit-mpc5744p.ld $(DEVKIT_OUT)/devkit_boot.o $(DEVKIT_OUT)/hil_case.o $(DEVKIT_OUT)/liboxide_rtos.a -o $(DEVKIT_OUT)/hil-$(UID).elf; \
	$(E200_NM) $(DEVKIT_OUT)/hil-$(UID).elf | grep -q ' T oxide_on_tick'; \
	$(E200_OBJCOPY) -O ihex $(DEVKIT_OUT)/hil-$(UID).elf $(DEVKIT_OUT)/hil-$(UID).hex; \
	grep -q ':08000000015A0000' $(DEVKIT_OUT)/hil-$(UID).hex; \
	rm -f $(DEVKIT_RELEASE)/examples/$(HIL_EXAMPLE); \
	find $(DEVKIT_RELEASE)/build -type f -name $(HIL_EXAMPLE) -delete; \
	mkdir -p hil/results/$(UID); \
	echo "hil image $(DEVKIT_OUT)/hil-$(UID).elf"; \
	echo "hil hex $(DEVKIT_OUT)/hil-$(UID).hex"

hil-flash: hil-build
	test -x "$(OPENSDA)"
	port="$(OPENSDA_PORT)"; \
	if [ -z "$$port" ]; then \
		port=$$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1]); s.close()'); \
	fi; \
	"$(OPENSDA)" flash --port "$$port" $(DEVKIT_OUT)/hil-$(UID).hex
