# Theme test protocol

Run the complete deterministic host suite from the repository root:

```sh
python3 -m unittest tests.themes.test_themes tests.usb_transfer.test_transfer -v
```

The suite rebuilds Tokyo Night byte-for-byte, invokes the real ARM Rust compiler, checks every optional hook separately and all hooks together, validates the ELF and LCTH v2 descriptors, compiles PNG and JPEG assets to RGB565, and deliberately corrupts headers, hook offsets, payload bytes, checksums, and scripts.

The protocol tests model the complete `INIT_THEME` / `SEND_THEME` authorization exchange. They mix sector-aligned NWA records and themes, verify first-fit reuse after deletion, cross the settings-sector hole, reject concurrent reservations, and prove that a sender cannot change the granted address or length.

The source-contract tests keep the kernel, ABI, UI, and WebUSB command numbers and script ABI synchronized. They also exercise 64-byte legacy and 256-byte fast USB framing and assert that neither `hardware/` nor `bootloader/` is part of the feature.

After the host suite, run the firmware checks:

```sh
cargo check --workspace
make all
make visual-test
```

For a final emulator smoke test, boot `build/librecalc.dfu`, enter the kernel with OK, open Settings, select the installed Tokyo Night theme, move between rows, and press OK/EXE. Confirm the palette and icons, a moving focus comet and subtle background pixels, and the coloured click burst. The calculator must remain responsive while the animation is active.
