# UnboundOS themes

A theme is authored in a folder containing `main.json` and its PNG or JPEG icons. Build it with:

```sh
python3 tools/theme_builder.py themes/tokyo-night/main.json
```

The command validates every field, converts each icon to a 24×24 little-endian RGB565 bitmap, compiles the safe effect description, and writes a ready-to-install `.theme` bundle next to `main.json`. Pillow is required (`python3 -m pip install Pillow`).

## `main.json`

```json
{
  "schema": 1,
  "id": "my-theme",
  "name": "My theme",
  "author": "Name",
  "colors": {
    "background": "#16161e", "surface": "#1a1b26",
    "track": "#292e42", "text": "#c0caf5",
    "secondary": "#787c99", "accent": "#7aa2f7",
    "focus": "#7aa2f7", "ring": "#bb9af7",
    "focus_text": "#ffffff"
  },
  "icons": {
    "Calcul": "icons/calculation.png",
    "Paramètres": "icons/settings.jpg"
  },
  "effect": {
    "type": "pixel_sparkle", "trigger": "focus_and_activate",
    "color": "#bb9af7", "count": 6, "duration_ms": 420, "radius": 18
  }
}
```

Icon keys are the canonical first app name stored in the app header (currently French for translated built-in apps). Unknown apps simply retain their normal Graphite icon. Images are cropped to a centered square, resized, composited on the theme surface, and encoded without runtime decoding.

The v1 script language is deliberately declarative. It supports `none` and `pixel_sparkle`, with the triggers `focus`, `activate`, or `focus_and_activate`. Counts, duration and radius are capped by the builder and checked again by the kernel. Themes cannot execute native code, access files, call syscalls, or modify application data.

The binary format starts with a 128-byte `LCTH` header followed by fixed-size icon entries and RGB565 data. It contains its total size, sector-rounded slot size, FNV-1a checksum, palette, display metadata and effect bytecode. The kernel validates all offsets, dimensions and limits before making a transferred theme visible.

A v1 bundle is limited to 64 KiB (one flash sector). No space is reserved permanently: the kernel allocates that sector from the same first-fit pool as NWA apps only when `INIT_THEME` succeeds.
