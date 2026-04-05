# restaurant-kernel/Makefile — Build & run targets for QEMU AArch64
#
# Prerequisites:
#   • rustup target add aarch64-unknown-none
#   • qemu-system-aarch64 (brew install qemu / apt install qemu-system-arm)
#   • aarch64-none-elf-gdb (optional, for `make debug` + `make gdb`)
#
# Quick start:
#   $ make run          # build + boot in QEMU (press Ctrl-A X to quit)
#   $ make run-release  # same, but with LTO and optimisations

# ── Toolchain ──────────────────────────────────────────────────────────────

CROSS_COMPILE ?= aarch64-none-elf-
GDB           ?= $(CROSS_COMPILE)gdb
QEMU          ?= qemu-system-aarch64

# ── QEMU flags ─────────────────────────────────────────────────────────────

QEMU_MACHINE  := virt
QEMU_CPU      := cortex-a57
QEMU_RAM      := 512M
QEMU_FLAGS    := -M $(QEMU_MACHINE) -cpu $(QEMU_CPU) -m $(QEMU_RAM) -nographic

# Kernel image paths (relative to project root)
KERNEL_DEBUG   := target/aarch64-unknown-none/debug/restaurant-kernel
KERNEL_RELEASE := target/aarch64-unknown-none/release/restaurant-kernel

# ── Phony targets ──────────────────────────────────────────────────────────

.PHONY: all build run release run-release debug gdb clean check clippy doc

# ── Default ────────────────────────────────────────────────────────────────

all: build

# ── Build ──────────────────────────────────────────────────────────────────

build:
	cargo build

release:
	cargo build --release

check:
	cargo check

clippy:
	cargo clippy

doc:
	cargo doc --no-deps

# ── Run in QEMU ────────────────────────────────────────────────────────────

run: build
	$(QEMU) $(QEMU_FLAGS) -kernel $(KERNEL_DEBUG)

run-release: release
	$(QEMU) $(QEMU_FLAGS) -kernel $(KERNEL_RELEASE)

# ── Debug (QEMU waits for GDB on :1234) ───────────────────────────────────

debug: build
	$(QEMU) $(QEMU_FLAGS) -kernel $(KERNEL_DEBUG) -S -s

debug-release: release
	$(QEMU) $(QEMU_FLAGS) -kernel $(KERNEL_RELEASE) -S -s

# ── GDB client (connect to a running `make debug` session) ────────────────

gdb:
	$(GDB) $(KERNEL_DEBUG) -ex "target remote :1234"

gdb-release:
	$(GDB) $(KERNEL_RELEASE) -ex "target remote :1234"

# ── Clean ──────────────────────────────────────────────────────────────────

clean:
	cargo clean
