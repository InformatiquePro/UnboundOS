# Hello World app

This example builds a standalone UnboundOS app that the WebUSB page can flash.

## Build

From the repository root:

```sh
make example-hello
```

The output is `build/examples/hello-world.bin`. It is exactly 64 KiB and
contains an `LCAP` schema 2 header, so it is ready for the app upload form in
`web/index.html`.

## Flash from the web page

1. Build the example with `make example-hello`.
2. Open `web/index.html` in Chrome or Chromium.
3. Connect the calculator.
4. Select `build/examples/hello-world.bin`.
5. Keep the address at `0x90200000`. This is the dedicated user-app slot;
   `0x90100000` contains `home` and is protected.
6. Confirm the upload and wait for 100%.

The app is placed in the dedicated user-app sector. Reboot the calculator and
launch it from the app launcher.
