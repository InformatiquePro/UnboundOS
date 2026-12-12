# Theme test protocol

Run the complete host-side suite from the repository root:

```sh
python3 -m unittest tests.themes.test_themes tests.usb_transfer.test_transfer -v
```

The suite rebuilds Tokyo Night byte-for-byte, compiles both PNG and JPEG assets, validates every bundle table, corrupts metadata and payload bytes, checks effect limits, and models the two-phase `INIT_THEME` / `SEND_THEME` exchange.

The storage tests mix sector-aligned NWA records and themes, verify first-fit reuse after deletion, cross the settings-sector hole, reject concurrent reservations, and ensure that an address or length different from the one granted by the kernel cannot be written.

Source-contract tests keep the kernel and WebUSB command numbers synchronized, exercise both 64-byte legacy and 256-byte fast transfer framing, and ensure the NWA allocator delegates to the shared record scanner. `make all` and `make visual-test` provide the firmware and emulator layers after these deterministic tests pass.
