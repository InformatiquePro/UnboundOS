# AGENTS.md: debugging LibreCalc in the N0120 emulator

LibreCalc runs on the NumWorks N0120. To see what the firmware actually does
without a physical calculator, use the
[N0120 emulator](https://github.com/NumCrack/N0120-Emulator/). It loads
`build/librecalc.dfu` directly and has headless modes that save the LCD as PNG.
Agents usually have no display, so prefer those modes over the GUI.

## 1. Clone and build the emulator

The Makefile expects the emulator next to this repository (`../N0120-Emulator`).
To use another location, pass `EMULATOR_DIR=/path` or `EMULATOR=/path/to/binary`
to `make`.

```sh
git clone https://github.com/NumCrack/N0120-Emulator/ ../N0120-Emulator
make emulator        # runs ../N0120-Emulator/linux/build.sh
```

This produces `../N0120-Emulator/target/dist/numworks-linux-$(uname -m)`.
Building it requires:

- a recent stable Rust toolchain (the emulator uses edition 2024). LibreCalc's
  `rust-toolchain.toml` does not apply there, because the build runs from the
  emulator's own directory.
- the usual X11/Wayland development libraries for `eframe`. The headless modes
  below still need the binary to link, but they open no window.

To check the build:
`../N0120-Emulator/target/dist/numworks-linux-x86_64 --probe build/librecalc.dfu 1000`
should print `paused at instruction limit | PC=0x0800...`.

## 2. Build LibreCalc

```sh
make all             # produces build/librecalc.dfu plus *.elf files with symbols
```

## 3. Visual regression tests (start here)

```sh
make visual-test     # builds, replays every scenario, compares every frame
```

- Scenarios are in `tests/visual/scenarios.txt`, one per line:
  `name: KEY KEY ...`. Key names come from `Key` in
  `kernel/abi/src/syscalls.rs` (case-insensitive).
- `wait` lets about 0.25 s of guest time pass. Add `wait wait` after anything
  that starts the kernel or an app. A key pressed while the screen is still
  loading is silently dropped, and the frames then show the wrong thing.
- Frames are written to `build/visual/<name>/`: `00-boot.png`,
  `NN-key-<index>.png` after each key, and `99-after-idle.png`. The emulator's
  output is saved in `emulator.log` in the same folder.
- Goldens are in `tests/visual/golden/<name>/`. Frames are compared pixel by
  pixel, and the emulator is deterministic, so any difference is a real change.
- After an intended UI change, **open the new frames and look at them**, then
  run `make visual-update` and commit the goldens. Never update goldens just to
  make the test pass.
- Run selected scenarios with
  `EMULATOR=... python3 tools/visual_test.py home calculation`.

## 4. Emulator modes for ad-hoc debugging

`E=../N0120-Emulator/target/dist/numworks-linux-x86_64`

**Screenshots after key presses** (this is what the test runner uses):

```sh
printf '\377' > /tmp/ext.bin   # --exercise requires an external image; the DFU overwrites it
N120_EXERCISE_KEYBOARD=revised N120_EXERCISE_BOOT_LCD_WRITES=1 \
N120_EXERCISE_BOOT_INSTRUCTIONS=2000000000 N120_EXERCISE_OBSERVE_SECONDS=3 \
  $E --exercise build/librecalc.dfu /tmp/ext.bin /tmp/shots 4 7 7 4
```

The arguments after the output folder are raw switch indices. For each frame,
the log prints PC, cycle count, LCD write count and backlight. If the firmware
faults, the run stops with an error that names the address and opcode.

**Run N instructions and dump registers:**

```sh
$E --probe build/librecalc.dfu 200000000
N120_PROBE_TRACE_STEPS=50 $E --probe build/librecalc.dfu 200000000   # + instruction trace
```

Without key presses the firmware stays in the bootloader menu. To reach the
kernel, use `--exercise` with `OK` (4).

**GDB:**

```sh
$E --gdb-serve build/librecalc.dfu - 127.0.0.1:3333 &
arm-none-eabi-gdb build/librecalc-kernel.elf -ex 'target remote 127.0.0.1:3333'
```

Hardware breakpoints (`hbreak`) and watchpoints work, and no image patching is
needed. Load the ELF that matches the address:

| PC range | Code | ELF |
|---|---|---|
| `0x0800_0000`–`0x0807_FFFF` | bootloader (internal flash) | `build/librecalc-bootloader.elf` |
| `0x2000_0000`… | RAM (while in the bootloader, its RAM-resident code) | `build/librecalc-bootloader.elf` |
| `0x9000_0000`–`0x9007_FFFF` | kernel | `build/librecalc-kernel.elf` |
| `0x9008_0000`–`0x900B_FFFF` | `graphite-ui` library | `build/graphite-ui.elf` |
| `0x900C_0000`–`0x900F_FFFF` | math library | `build/librecalc-math.elf` |
| `0x9010_0000`… | apps, 4 KiB-aligned in `make` order (`home` first) | `build/<app>.elf` |

To turn a faulting PC into a source line, run `addr2line -fe <elf> <pc>` with
`arm-none-eabi-addr2line` or `llvm-addr2line`. `--gdb-serve` also works for
one-off inspection with `-batch -ex ...`.

**GUI** (only if a display is available): `make run`. In
**Tools → Project**, set **Keyboard** to **Revised**; otherwise the keys do
nothing. F12 saves a screenshot.

## Key indices

| Key | Idx | Key | Idx | Key | Idx |
|---|---|---|---|---|---|
| Left | 0 | Up | 1 | Down | 2 |
| Right | 3 | OK | 4 | Back | 5 |
| Home | 6 | OnOff | 8 | Shift | 12 |
| Alpha | 13 | Backspace | 17 | EXE | 52 |
| 0 | 48 | 1–3 | 42–44 | 4–6 | 36–38 |
| 7–9 | 30–32 | + − × ÷ | 45 46 39 40 | (wait) | 7 |

The full list is in `kernel/abi/src/syscalls.rs`; the emulator uses the same
numbering.

## Known emulator limitations

- **Keyboard wiring:** LibreCalc's bootloader uses the revised keyboard wiring
  (PC9/PC11). Headless runs must set `N120_EXERCISE_KEYBOARD=revised`, and in
  the GUI select **Keyboard: Revised**.
- **Unsupported instructions** stop the run with `unsupported instruction at
  <pc>: <encoding>`. That is an emulator gap, not a LibreCalc bug: implement the
  instruction in the emulator (`emulator/src/cpu/decode/wide.rs` and
  `emulator/src/cpu/mod.rs`, with a test in `emulator/tests/emulator.rs`)
  rather than working around it in LibreCalc. SMMUL, which Rust's float
  formatting uses, was one; it now works, so EXE in Calcul can be tested.
- Timing is modelled, not cycle-exact: DMA, caches/MPU, and some timer and LCD
  features are limited (see the emulator README). If something only fails in the
  emulator, check it on hardware before changing LibreCalc.
- `--exercise` holds each key for a fixed number of cycles. If a press needs to
  be longer, set `N120_EXERCISE_PRESS_CYCLES` / `N120_EXERCISE_RELEASE_CYCLES`;
  this applies to every key.
