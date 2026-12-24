# Shared build of the vendor_examples images (Rust ports of the NXP DEVKIT-MPC5744P examples).
# rustc has no VLE backend, so: rustc -> LLVM bitcode (fat LTO) -> e200 llc (+vle) -> lld,
# as devkit-mpc5744p/Makefile. An example's Makefile sets BIN (its crate name) and includes this.
# Reference: plans/20261223_024108_vendor-examples-rust-ports.md
VE       := $(patsubst %/,%,$(dir $(lastword $(MAKEFILE_LIST))))
ROOT     := $(VE)/..
E200_BIN ?= /opt/e200-toolchain/bin
OUT      := target/target/release/image
ELF      := $(OUT)/$(BIN).elf
HEX      := $(OUT)/$(BIN).hex
FEATS    := +vle,+efpu2,-altivec
BOOT_S   := $(ROOT)/examples/devkit_mpc5744p_boot.s
IRQ_S    := $(VE)/rt/irq.s
LINK_LD  := $(ROOT)/targets/devkit-mpc5744p.ld
# RTOS := 1 in an example's Makefile also links the OxideRTOS context switch and tracks the kernel.
ifeq ($(RTOS),1)
PORT_S   := $(ROOT)/src/port_e200.s
PORT_O   := $(OUT)/port.o
KERNEL   := $(wildcard $(ROOT)/src/*.rs $(ROOT)/src/kernel/*.rs)
endif
CLANG    := $(E200_BIN)/powerpc-unknown-eabi-clang --target=powerpc-unknown-eabi -mcpu=e200z4251n3 -mvle

.PHONY: all
all: $(HEX)

# A2L file for an XCP master, written beside the HEX when the image has an xcp_symbols
# section (the xcp-server macros) and xcp-a2l is found. The ELF has no DWARF, so xcp-a2l
# takes each type from the variable's size. `make a2l` fails where `make` only warns.
XCP_A2L  ?= xcp-a2l
A2L      := $(OUT)/$(BIN).a2l
SYM      := $(OUT)/$(BIN).sym
HAS_XCP   = $(E200_BIN)/powerpc-unknown-eabi-llvm-readelf -S $(ELF) | grep -q ' xcp_symbols '

.PHONY: a2l a2l-auto
all: a2l-auto
a2l-auto: $(HEX)
	@if ! $(HAS_XCP); then :; \
	elif command -v $(XCP_A2L) >/dev/null 2>&1; then $(MAKE) --no-print-directory a2l; \
	else echo "Warning: $(XCP_A2L) not found, $(notdir $(A2L)) not written. Set XCP_A2L=/path/to/xcp-a2l." >&2; fi

a2l: $(A2L)

$(A2L): $(HEX)
	@$(HAS_XCP) || { echo "$(ELF) has no xcp_symbols section" >&2; exit 1; }
	$(E200_BIN)/powerpc-unknown-eabi-llvm-nm -S --defined-only $(ELF) | awk 'NF == 4 && $$3 ~ /^[bBdDgGsS]$$/' > $(SYM)
	$(XCP_A2L) -q --elf $(ELF) --sym $(SYM) --out $@
	@echo "a2l: $@"

$(HEX): $(wildcard src/*.rs) Cargo.toml $(BOOT_S) $(IRQ_S) $(LINK_LD) $(wildcard $(VE)/rt/src/*.rs) $(wildcard $(ROOT)/oxidertos-hal/src/*.rs) $(PORT_S) $(KERNEL)
	cargo +nightly rustc --release --bin $(BIN) --target $(VE)/target.json \
		-Z build-std=core -Z build-std-features=compiler-builtins-mem -Z json-target-spec \
		-- --emit=llvm-bc -C linker=$(E200_BIN)/powerpc-unknown-eabi-ld.lld -C link-arg=--unresolved-symbols=ignore-all
	mkdir -p $(OUT)
	bc=$$(find target/target/release -name '$(subst -,_,$(BIN)).bc' -printf '%T@ %p\n' | sort -n | tail -n1 | cut -d' ' -f2-); \
	$(E200_BIN)/powerpc-unknown-eabi-opt -S "$$bc" -o $(OUT)/$(BIN).ll
	sed -e 's/"target-cpu"="generic"/"target-cpu"="e200z4251n3"/g' \
	    -e 's/"target-features"="-altivec/"target-features"="$(FEATS)/g' \
	    $(OUT)/$(BIN).ll > $(OUT)/fw-vle.ll
	$(E200_BIN)/powerpc-unknown-eabi-llc -O2 -mtriple=powerpc-unknown-unknown-eabi -mcpu=e200z4251n3 \
		-mattr=$(FEATS) -filetype=obj $(OUT)/fw-vle.ll -o $(OUT)/fw.o
	$(CLANG) -c $(BOOT_S) -o $(OUT)/boot.o
	$(CLANG) -c $(IRQ_S) -o $(OUT)/irq.o
	$(if $(PORT_S),$(CLANG) -c $(PORT_S) -o $(PORT_O))
	$(E200_BIN)/powerpc-unknown-eabi-ld.lld --gc-sections -T $(LINK_LD) $(OUT)/boot.o $(OUT)/irq.o $(PORT_O) $(OUT)/fw.o -o $(ELF)
	$(E200_BIN)/powerpc-unknown-eabi-llvm-objcopy -O ihex $(ELF) $(HEX)
	$(E200_BIN)/powerpc-unknown-eabi-llvm-size $(ELF)
	@echo "elf: $(ELF)"
