# UnboundOS themes

A theme is a folder containing a `main.json`, optional PNG/JPEG icons, and optional native Rust hooks. The builder validates and compiles the whole folder into one installable `.theme` or `.themes` file:

```sh
python3 tools/theme_builder.py themes/tokyo-night/main.json
```

Without `-o`, the result is written beside `main.json` using the theme id, for example `tokyo-night.theme`. The build needs Pillow, the repository Rust toolchain, the `thumbv7em-none-eabihf` target, `rust-lld`, and `rust-objcopy`. The output is reproducible for identical sources.

## Manifest

Use schema 2 for native scripts:

```json
{
  "schema": 2,
  "id": "my-theme",
  "name": "My theme",
  "author": "Name",
  "colors": {
    "background": "#1a1b26",
    "surface": "#24283b",
    "track": "#292e42",
    "text": "#a9b1d6",
    "secondary": "#565f89",
    "accent": "#7aa2f7",
    "focus": "#7aa2f7",
    "ring": "#ad8ee6",
    "focus_text": "#c0caf5"
  },
  "icons": {
    "Calcul": "icons/calculation.png",
    "Paramètres": "icons/settings.jpg"
  },
  "scripts": {
    "on_load": "scripts/on_load.rs",
    "on_frame": "scripts/on_frame.rs",
    "on_click": "scripts/on_click.rs"
  }
}
```

Every color is required. `background`, `surface`, and `track` control the main visual layers; `text` and `secondary` control typography; `accent`, `focus`, `ring`, and `focus_text` control interactive states.

Icon keys are the canonical first app name stored in the app header (currently French for translated built-in apps). Unknown apps keep their normal Graphite icon. PNG and JPEG are both supported. Each image is center-cropped, resized to 24×24, composited on the theme surface, and stored as little-endian RGB565, so the calculator does not need an image decoder.

Paths must stay inside the theme folder. A bundle contains at most 32 icons. LCTH v1/v2 bundles fit in one 64 KiB Flash sector. LCTH v3 bundles can occupy up to 1 MiB and receive as many contiguous 64 KiB sectors as their exact size requires.

## LCTH v3 launchers

Schema 3 lets the theme define the Home screen itself: absolute card rectangles, app placement, directional navigation, icon sizes, labels, colors, radii, focus feedback, and per-card focus animations. It produces a `.themes` bundle. See [`v3/README.md`](v3/README.md) and the complete [`Cupertino Deck`](v3/cupertino-deck/main.json) demo.

## Native Rust hooks

The `scripts` object is optional, and each hook is independently optional. At least one hook must be present when the object is used:

- `on_load` runs once when a UI instance starts using the theme. Use it to initialise `context.state`.
- `on_frame` runs for every theme animation frame. It is scheduled continuously at about 30 FPS if it does not request another delay.
- `on_click` runs once for every OK or EXE press, even when the application consumes that key.

Each source file defines one ordinary function:

```rust
use unbound_theme::{color, Context, Rect};

pub fn run(context: &mut Context) {
    context.pixel(12, 12, context.colors[color::ACCENT], 180);
    context.outline(
        Rect { x: 8, y: 8, width: 48, height: 24 },
        context.colors[color::RING],
        120,
        4,
    );
    context.request_frame(40);
}
```

`unbound_theme` is the small `no_std` SDK in `themes/sdk`. Its context provides:

- `now_ms`, `delta_ms`, and `frame` for animation;
- `focus` and `focus_rect` for the current widget;
- `colors`, indexed with the constants in `unbound_theme::color`;
- `events`, including `FOCUS_CHANGED`, `CLICK_OK`, and `CLICK_EXE`;
- 32 persistent `u32` words in `state`;
- `random()` for a fast per-instance pseudo-random sequence;
- `pixel`, `rect`, `outline`, and `line` drawing primitives;
- `request_frame(milliseconds)` to choose the next animation delay.

The command buffer holds 48 primitives per rendered frame. Additional primitives are ignored. Drawings are clipped to the 320×240 screen. Hook state belongs to the current application UI; it is reset when the active theme changes.

Scripts are compiled as Thumb-2 ARM Rust, embedded as an ELF relocatable object, checked by both the builder and kernel, relocated once at the dynamically allocated Flash address, and executed directly from external Flash. Writable ELF sections and unresolved strong symbols are rejected; persistent data therefore belongs in `context.state`.

These scripts are deliberately native and **not sandboxed**. They run with the same trust level as a native app and can crash or corrupt the running system if they use unsafe Rust or manufacture invalid pointers. Only install themes from authors you trust.

## Format and installation

LCTH v2 starts with a 128-byte header, followed by fixed-size icon entries, RGB565 pixels, alignment padding, and the compiled Rust ELF. The header includes its exact and sector-rounded sizes, FNV-1a checksum, palette, display metadata, script offset/length, ABI version, and optional hook offsets.

The web flasher first sends `INIT_THEME(length)`. The kernel answers only when the shared NWA/theme Flash pool has enough contiguous space and returns the exact address it reserved. Only then can that browser session use `SEND_THEME` for that address and length. No space is permanently reserved for themes.

Schema 1 bundles remain supported for compatibility. Their old declarative `pixel_sparkle` effect still works, but new themes should use schema 2 Rust hooks.
