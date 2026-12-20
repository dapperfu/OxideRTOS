# OxideRTOS demo image for the DEVKIT-MPC5744P.
# rustc has no VLE backend, so: rustc -> LLVM bitcode (fat LTO) -> e200 llc (+vle) -> lld.
# Development tools only; not part of `make qualified` in the parent repo.
E200_BIN ?= /opt/e200-toolchain/bin
BIN      ?= devkit-mpc5744p
OUT      := target/target/release/image
ELF      := $(OUT)/$(BIN).elf
HEX      := $(OUT)/$(BIN).hex
OPENSDA  ?= $(E200_BIN)/opensda
FEATS    := +vle,+efpu2,-altivec

.PHONY: all flash
all: $(HEX)

BOOT_S   := ../examples/devkit_mpc5744p_boot.s
PORT_S   := ../src/port_e200.s
LINK_LD  := ../targets/devkit-mpc5744p.ld
CLANG    := $(E200_BIN)/powerpc-unknown-eabi-clang --target=powerpc-unknown-eabi -mcpu=e200z4251n3 -mvle

$(HEX): $(wildcard src/*.rs src/bin/*.rs) Cargo.toml $(BOOT_S) $(PORT_S) $(LINK_LD) $(wildcard ../oxidertos-hal/src/*.rs) $(wildcard ../src/*.rs)
	cargo +nightly rustc --release --bin $(BIN) --target target.json \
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
	$(CLANG) -c $(PORT_S) -o $(OUT)/port.o
	$(E200_BIN)/powerpc-unknown-eabi-ld.lld --gc-sections -T $(LINK_LD) $(OUT)/boot.o $(OUT)/port.o $(OUT)/fw.o -o $(ELF)
	$(E200_BIN)/powerpc-unknown-eabi-llvm-objcopy -O ihex $(ELF) $(HEX)
	grep -qE '^:[0-9A-F]{2}000000015A0000' $(HEX)
	$(E200_BIN)/powerpc-unknown-eabi-llvm-size $(ELF)
	@echo "hex: $(HEX)"

flash: $(HEX)
	port=$$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1]); s.close()'); \
	"$(OPENSDA)" flash --port "$$port" $(HEX)
