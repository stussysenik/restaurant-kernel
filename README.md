# 🍽️ restaurant-kernel

> A bare-metal AArch64 kernel written in Rust, targeting the QEMU `virt` machine with eyes on real MediaTek hardware (Ulefone rugged phones).

**Status:** Bootable — UART console, exception vectors, MMU with identity-mapped 4 GiB, idle loop. No heap, no threads, no syscalls yet.

---

## Table of Contents

- [Why This Exists](#why-this-exists)
- [Architecture Overview](#architecture-overview)
- [Project Structure](#project-structure)
- [Prerequisites](#prerequisites)
- [Building](#building)
- [Running in QEMU](#running-in-qemu)
- [Debugging with GDB](#debugging-with-gdb)
- [Boot Sequence](#boot-sequence)
- [Memory Map](#memory-map)
- [Exception Handling](#exception-handling)
- [Why Rust (Not Zig)](#why-rust-not-zig)
- [Porting to Real Hardware (Ulefone / MediaTek)](#porting-to-real-hardware-ulefone--mediatek)
- [Roadmap](#roadmap)
- [License](#license)

---

## Why This Exists

This project started from a deceptively simple question: *"Can I write my own kernel for a phone?"*

The answer is yes — but the journey goes through understanding ARMv8-A exception levels, page table walkers, MMIO device drivers, and the thin line where software meets silicon. **restaurant-kernel** is that journey, distilled into a minimal, bootable, understandable kernel.

### Goals

1. **Educational** — every module is heavily commented. You should be able to read this codebase and understand what a kernel actually *does* in its first few milliseconds of life.
2. **Real hardware adjacent** — the architecture targets the same ARM Cortex-A cores (A53, A55, A76, A78) found in Ulefone phones with MediaTek Helio / Dimensity SoCs. The QEMU `virt` machine is our proving ground; the real phone is the destination.
3. **Dependency-free** — zero external crates. Everything is written from scratch: UART driver, page tables, exception vectors, print macros. You learn more when you build the pieces yourself.
4. **Actually bootable** — this isn't pseudocode. `make run` and it boots.

---

## Architecture Overview

```
┌─────────────────────────────────────────────────┐
│                 restaurant-kernel                │
│                                                 │
│  ┌──────────┐  ┌──────────┐  ┌──────────────┐  │
│  │  UART     │  │ Exception│  │   Memory     │  │
│  │  (PL011)  │  │ Vectors  │  │   (MMU/PT)   │  │
│  │  Driver   │  │ (16-entry│  │   4 GiB      │  │
│  │           │  │  table)  │  │  identity map)│  │
│  └─────┬─────┘  └──────────┘  └──────────────┘  │
│        │                                        │
│  ┌─────┴─────┐  ┌──────────────────────────┐    │
│  │ print! /  │  │   Boot Assembly           │    │
│  │ println!  │  │   (EL2→EL1, stack, BSS)   │    │
│  │ macros    │  │                            │    │
│  └───────────┘  └──────────────────────────┘    │
│                                                 │
│  ┌──────────┐  ┌──────────────────────────┐     │
│  │  board   │  │   panic handler          │     │
│  │  consts  │  │   (UART dump + halt)     │     │
│  └──────────┘  └──────────────────────────┘     │
└─────────────────────────────────────────────────┘
         │
    ┌────┴────┐
    │  QEMU   │
    │  virt   │
    │ machine │
    │(Cortex- │
    │  A57)   │
    └─────────┘
```

### Exception Levels

```
  EL2  ──── HCR_EL2, CNTHCTL_EL2 configured ────┐
         │   ERET drops us to EL1                │
  EL1  ◄─┘                                        │
         │   Kernel runs here                     │
         │   MMU, exceptions, page tables all EL1 │
  EL0  ──── (future: user-space processes)        │
```

---

## Project Structure

```
restaurant-kernel/
├── Cargo.toml              # no_std, zero external dependencies
├── Makefile                # build, run, debug, clean targets
├── aarch64-qemu.ld         # Linker script (loads at 0x4020_0000)
├── .cargo/
│   └── config.toml         # aarch64-unknown-none target + linker flags
├── src/
│   ├── main.rs             # Boot assembly (global_asm!) + kernel_main()
│   ├── uart.rs             # PL011 UART driver (115200 baud, 8N1, FIFO)
│   ├── macros.rs           # print! / println! with spinlock
│   ├── board.rs            # QEMU virt MMIO addresses, PL011 register map
│   ├── exceptions.rs       # 16-entry exception vector table + ESR decoder
│   ├── memory.rs           # L0→L1 page tables, MAIR/TCR/TTBR0/SCTLR config
│   └── panic.rs            # Panic handler — UART dump + WFE halt
└── README.md               # You are here
```

---

## Prerequisites

| Tool | Install | Notes |
|------|---------|-------|
| **Rust nightly or stable** | [rustup.rs](https://rustup.rs) | Stable works as of Rust 1.85+ |
| **aarch64-unknown-none target** | `rustup target add aarch64-unknown-none` | Bare-metal ARM64 |
| **QEMU** | `brew install qemu` (macOS) or `apt install qemu-system-arm` (Linux) | For running the kernel |
| **(Optional) GDB** | `brew install aarch64-none-elf-gdb` | For step-debugging |

---

## Building

```bash
# Install the bare-metal ARM64 target (one-time)
rustup target add aarch64-unknown-none

# Build
cargo build

# Or use the Makefile
make build
```

The output ELF lives at:
```
target/aarch64-unknown-none/debug/restaurant-kernel
```

---

## Running in QEMU

```bash
make run
```

Or the explicit command:

```bash
qemu-system-aarch64 \
  -M virt \
  -cpu cortex-a57 \
  -m 512M \
  -kernel target/aarch64-unknown-none/debug/restaurant-kernel \
  -nographic
```

You should see:

```
╔════════════════════════════════════════════════╗
║            Restaurant Kernel v0.1.0           ║
║            AArch64  •  Rust  •  Bare Metal     ║
║            Target: QEMU virt (Cortex-A57)      ║
╚════════════════════════════════════════════════╝

[boot] Installing exception vector table...
[boot] VBAR_EL1 set — 16 exception vectors active

[boot] Building identity-mapped page tables...
[boot] MMU online  — 4 GiB identity-mapped (1 GiB blocks)
[boot] L1 d-cache + i-cache enabled

All systems operational. Entering idle loop.
```

**To exit QEMU:** press `Ctrl-A` then `X`.

---

## Debugging with GDB

Terminal 1 — launch QEMU in debug mode (paused, GDB server on `:1234`):

```bash
make debug
```

Terminal 2 — attach GDB:

```bash
make gdb
```

Then inside GDB:

```
(gdb) break kernel_main
(gdb) continue
(gdb) stepi
(gdb) info registers
(gdb) x/10i $pc
```

---

## Boot Sequence

Here's what happens in the first ~microseconds after power-on:

```
 QEMU loads ELF → jumps to _start (EL2 or EL1)
        │
        ▼
 ┌──────────────────┐
 │  Secondary CPUs  │──→ WFE loop (parked forever)
 │  check MPIDR     │
 └────────┬─────────┘
          │ CPU 0 only
          ▼
 ┌──────────────────┐
 │  Check CurrentEL │
 │  EL2? → configure│
 │  HCR_EL2.RW = 1  │
 │  ERET → EL1      │
 └────────┬─────────┘
          │ now at EL1
          ▼
 ┌──────────────────┐
 │  Set SP =        │
 │  __stack_top     │
 └────────┬─────────┘
          ▼
 ┌──────────────────┐
 │  Zero .bss       │
 │  (__bss_start →  │
 │   __bss_end)     │
 └────────┬─────────┘
          ▼
 ┌──────────────────┐
 │  bl kernel_main  │
 │  (Rust code)     │
 └────────┬─────────┘
          │
          ▼
 ┌──────────────────┐   ┌────────────────┐
 │  UART init       │──→│ Exception init │──→┐
 └──────────────────┘   └────────────────┘   │
                                             ▼
                                   ┌──────────────────┐
                                   │  MMU init        │
                                   │  Page tables     │
                                   │  MAIR/TCR/TTBR0  │
                                   │  SCTLR: M+C+I    │
                                   └────────┬─────────┘
                                            │
                                            ▼
                                   ┌──────────────────┐
                                   │  Idle loop       │
                                   │  WFE forever     │
                                   └──────────────────┘
```

---

## Memory Map

The kernel identity-maps the first 4 GiB of physical address space using 1 GiB block entries in a two-level page table:

| VA = PA Range | Size | Memory Type | Contents |
|---|---|---|---|
| `0x0000_0000` – `0x3FFF_FFFF` | 1 GiB | Device-nGnRnE | MMIO: PL011 UART, GIC-400, timers |
| `0x4000_0000` – `0x7FFF_FFFF` | 1 GiB | Normal WB Cacheable | RAM: kernel image, stack, heap (future) |
| `0x8000_0000` – `0xBFFF_FFFF` | 1 GiB | Normal WB Cacheable | RAM: extended (future heap / user pages) |
| `0xC000_0000` – `0xFFFF_FFFF` | 1 GiB | Normal WB Cacheable | RAM: extended / reserved |

### Page Table Layout

```
L0 table (512 entries × 512 GiB = 256 TiB)
 └─ L0[0] → L1 table (512 entries × 1 GiB = 512 GiB)
               ├─ L1[0] → 0x0000_0000 Device (MMIO)
               ├─ L1[1] → 0x4000_0000 Normal  (RAM)
               ├─ L1[2] → 0x8000_0000 Normal  (RAM)
               └─ L1[3] → 0xC000_0000 Normal  (RAM)
```

### Key QEMU virt addresses

| Device | Base Address | Size |
|--------|-------------|------|
| PL011 UART0 | `0x0900_0000` | 4 KiB |
| PL011 UART1 | `0x0900_1000` | 4 KiB |
| GIC-400 Distributor | `0x0800_0000` | 4 KiB |
| GIC-400 CPU Interface | `0x0801_0000` | 4 KiB |
| DRAM | `0x4000_0000` | configurable |
| Kernel load address | `0x4020_0000` | — |

---

## Exception Handling

The kernel installs a full 16-entry ARMv8-A exception vector table:

| Offset | Exception Type | Target EL / SP |
|--------|---------------|----------------|
| `0x000` | Synchronous | Current EL, SP0 |
| `0x080` | IRQ | Current EL, SP0 |
| `0x100` | FIQ | Current EL, SP0 |
| `0x180` | SError | Current EL, SP0 |
| `0x200` | Synchronous | Current EL, SPx |
| `0x280` | IRQ | Current EL, SPx |
| `0x300` | FIQ | Current EL, SPx |
| `0x380` | SError | Current EL, SPx |
| `0x400` | Synchronous | Lower EL, AArch64 |
| `0x480` | IRQ | Lower EL, AArch64 |
| `0x500` | FIQ | Lower EL, AArch64 |
| `0x580` | SError | Lower EL, AArch64 |
| `0x600` | Synchronous | Lower EL, AArch32 |
| `0x680` | IRQ | Lower EL, AArch32 |
| `0x700` | FIQ | Lower EL, AArch32 |
| `0x780` | SError | Lower EL, AArch32 |

Each handler dumps `ESR_EL1`, `ELR_EL1`, `FAR_EL1`, `SPSR_EL1`, decodes the Exception Class (EC), and halts.

---

## Why Rust (Not Zig)

Both Rust and Zig are strong choices for bare-metal development. Here's why Rust won out for this project:

| Factor | Rust | Zig |
|--------|------|-----|
| **Bare-metal ARM64 target** | First-class `aarch64-unknown-none` built into rustup | Manual cross-compilation setup |
| **Ecosystem** | `cortex-a`, `tock-registers`, `bitflags`, `spin` crates | Very thin bare-metal ecosystem |
| **Safety** | Borrow checker catches use-after-free, data races at compile time | Manual memory management (C-like) |
| **`no_std` support** | Mature, well-documented | Works but fewer examples |
| **Kernel adoption** | Linux kernel officially supports Rust; Redox, Theseus, Tock OS | Much fewer real-world kernel projects |
| **Tutorials** | [Writing an OS in Rust](https://os.phil-opp.com), Google's bare-metal Rust course | Fewer ARM-specific resources |
| **Compile speed** | Slower (but acceptable for this scale) | Faster — one of Zig's biggest strengths |

Zig is excellent — simpler semantics, great C interop, fast compilation. But for kernel work on ARM64 in 2025, Rust's type system, ecosystem, and real-world kernel adoption make it the more comfortable and productive choice.

---

## Porting to Real Hardware (Ulefone / MediaTek)

Ulefone phones use MediaTek SoCs (Helio G95, Dimensity 7050, etc.) — all ARM Cortex-A cores in big.LITTLE configurations. Porting this kernel to real hardware requires:

### What needs to change

| Component | QEMU virt | MediaTek SoC | Change needed |
|-----------|-----------|-------------|---------------|
| UART | PL011 @ `0x0900_0000` | MediaTek UART @ SoC-specific address | New UART driver |
| Interrupt controller | GIC-400 / GICv2 | GIC-600 / GICv3 on Dimensity | Updated GIC driver |
| Boot protocol | ELF loaded by QEMU | MediaTek preloader → DA → boot.img | Boot image packaging |
| Timer | ARM Generic Timer | Same (ARM Generic Timer) | Minimal — just read CNTFRQ_EL0 |
| Clock tree | Not needed | PLL configuration needed for UART/timer | New clock driver |
| Pin mux / GPIO | Not needed | Must configure pin controller | New pinctrl driver |

### Steps to boot on real Ulefone

1. **Unlock the bootloader** — Ulefone provides bootloader unlock on some models
2. **Get the UART console** — most MediaTek boards expose UART pads on the PCB; you'll need a USB-TTL adapter and possibly opening the phone case
3. **Write a MediaTek UART driver** — replace `src/uart.rs` with the MediaTek UART registers (usually compatible with 8250/16550A)
4. **Package as a boot.img** — MediaTek's preloader expects an Android boot image format with a specific header
5. **Flash via `fastboot boot`** — test without permanent changes: `fastboot boot boot.img`
6. **Or use MTK exploit** — some MediaTek bootroms have known vulnerabilities (mtkclient) that allow booting custom code without unlocking

> ⚠️ **Warning:** Flashing a custom kernel to your phone can permanently brick it. Always test on QEMU first, use `fastboot boot` (temporary), and keep a backup of your stock firmware.

---

## Roadmap

### v0.1.0 — *Current*
- [x] Boot assembly (EL2 → EL1 transition)
- [x] PL011 UART driver
- [x] `print!` / `println!` macros
- [x] Exception vector table (16 entries)
- [x] Identity-mapped page tables (4 GiB)
- [x] MMU + caches enabled
- [x] Panic handler with UART dump

### v0.2.0 — *Next*
- [ ] Heap allocator (linked-list or bump allocator)
- [ ] GIC-400 / GICv2 driver (interrupt controller)
- [ ] ARM Generic Timer driver + uptime counter
- [ ] Timer interrupts (EL1 physical timer)
- [ ] Keyboard input from UART (basic shell)

### v0.3.0
- [ ] Context switching
- [ ] Cooperative multitasking / round-robin scheduler
- [ ] Kernel threads
- [ ] Virtual memory (4 KiB page mappings, user/kernel split)
- [ ] User-space EL0 support with syscall interface

### v0.4.0
- [ ] FAT32 / simple filesystem
- [ ] SD card driver (on QEMU virt)
- [ ] `exec()` — load and run userspace binaries
- [ ] Basic shell with commands

### v0.5.0
- [ ] MediaTek UART driver
- [ ] GIC-600 / GICv3 support
- [ ] boot.img packaging for MediaTek
- [ ] First boot on real hardware

---

## License

This project is released into the public domain under the **Unlicense**. Do whatever you want with it. Learn, break things, build something better.

```
This is free and unencumbered software released into the public domain.

Anyone is free to copy, modify, publish, use, compile, sell, or
distribute this software, either in source code form or as a compiled
binary, for any purpose, commercial or non-commercial, and by any
means.
```
