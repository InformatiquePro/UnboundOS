# USB transfer test bench

These tests do not flash a calculator. They model the bytes exchanged by
`web/usb.js`, the `Transfer` state machine in `kernel/src/usb.rs`, and the
observable OSPI operations in `kernel/src/flash_update.rs`.

Run them from the repository root:

```sh
python3 -m unittest tests.usb_transfer.test_transfer tests.usb_transfer.test_external_app -v
```

For a compact diagnostic trace:

```sh
python3 tests/usb_transfer/trace.py
```

If the N0120 emulator is available next to the repository, the integration
test sends the first real packet to the compiled firmware through USB/IP:

```sh
python3 tests/usb_transfer/emulator_usbip.py
```

It prints the first ACK and either the completion status or a reproducible
post-ACK timeout from the actual kernel. It never writes a physical device.
The current emulator starts in the bootloader menu and does not inject the
required `OK` key before USB/IP, so it may print `SKIP` instead of running the
userland USB test; that is an emulator setup limitation, not a transfer result.

The most useful test is `test_timeout_after_ack_stops_at_first_block`. It
reproduces the browser log where `Paquet reçu` (status `5`) is returned but the
completion status (`0`) never arrives. That proves the host packet loop is
waiting for the device's Flash operation; it is not sending packet 2 too soon.
With page buffering, status `0` confirms that the packet was accepted into the
RAM page buffer; the actual Flash operation happens when that buffer reaches
256 bytes or when the transfer ends.

The legacy full-transfer test checks the exact 64-byte Full-Speed layout: 9
bytes of header plus 55 bytes of app data in packet 1, then 64-byte packets.
It remains in the suite to ensure an old web flasher can still use a new
kernel.

The fast protocol advertises a 256-byte logical block through vendor request
`0x05`. WebUSB submits one logical block at a time; the USB controller still
splits it into at most four physical Full-Speed packets of 64 bytes. New
commands `0x15` (native app) and `0x16` (reserved NWA file) receive one final
status per logical block. If capability negotiation fails, the browser falls
back to the legacy commands and 64-byte transfers.

The tests reconstruct every 256-byte block from its physical packets,
including a final block exactly 64 bytes long. Complete native and NWA
transfers verify byte-for-byte Flash content, NWA placement reservations,
protected address rejection, and the reduction from 1,025 legacy blocks to
257 fast blocks for a 64 KiB app. Flash is still programmed one complete
256-byte page at a time and uses the bootloader-compatible `0x33` then `0x32`
command sequence.

USB-installed apps use the dedicated slot `0x90200000`. The built-in range
starts at `0x90100000` and contains `home`, so the protocol rejects attempts to
write there. Startup validation ignores invalid app metadata and continues
booting `home` when the user slot contains a damaged image.

`test_external_app.py` also builds the real `hello-world.bin`, places it in
that user slot and launches it in the headless N0120 emulator. It verifies the
complete Home → external app → Home path and locks the historical Graphite UI
variant order used by already-compiled native applications. New shared UI
variants must be appended so that installed binaries keep their meaning.
