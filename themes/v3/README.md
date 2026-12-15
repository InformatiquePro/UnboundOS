# LCTH v3

LCTH v3 keeps the palette, per-app RGB565 icons, and native Rust hooks of v2, and adds a complete launcher description. The theme can place each app anywhere on the 320×240 Home screen instead of inheriting the standard grid.

The reference theme is **Cupertino Deck**. Its two large feature cards, four compact cards, five-icon dock, explicit navigation graph, variable icon sizes, rounded surfaces, focus scale/lift animations, ambient pixels, and click burst are all defined by the theme:

```sh
python3 themes/v3/build_demo.py
```

This regenerates the PNG assets and `themes/v3/cupertino-deck/cupertino-deck.themes`. To build another v3 manifest:

![Cupertino Deck preview](cupertino-deck/preview.png)

```sh
python3 themes/v3/build.py path/to/main.json
```

## Launcher manifest

Set `schema` to `3`, retain the nine-color `colors` object documented in `themes/README.md`, and add `launcher`:

```json
{
  "status_bar": false,
  "initial": "calculate",
  "items": [
    {
      "id": "calculate",
      "app": "Calcul",
      "launch": "displayed",
      "rect": [10, 10, 145, 72],
      "navigation": {
        "left": "graph",
        "right": "graph",
        "up": "clock",
        "down": "sequences"
      },
      "style": {
        "show": ["icon", "label"],
        "content": "row",
        "background": "surface",
        "text": "text",
        "radius": 18,
        "icon_size": 40,
        "font": "title",
        "highlight": true
      },
      "animation": {
        "type": "scale",
        "duration_ms": 170,
        "amount": 3
      }
    }
  ]
}
```

- `rect` is `[x, y, width, height]` in screen pixels and must remain inside 320×240.
- `app` is the canonical app name. `"*"` takes the next installed app not yet assigned, which lets a layout accommodate third-party apps.
- `launch` defaults to `"displayed"`; it can name another app or be `"none"`.
- Navigation targets another item `id`; omitted directions use Graphite's spatial navigation.
- `show` contains `icon`, `label`, or both. `content` is `row` or `column`.
- Launcher colors name one of the nine palette entries; `background` also accepts `transparent`.
- Fonts are `small`, `body`, and `title`. Animations are `none`, `scale`, and `lift`.
- The format accepts 1–64 launcher items and 0–32 icons. A v3 icon entry may use `{ "file": "icon.png", "size": 40 }`, with sizes from 8 to 64 pixels.

Unknown or absent named apps are skipped. The remaining items keep their original layout indices, so explicit navigation continues to point to stable records; a missing target simply does nothing.

## Binary contract and limits

Every bundle begins with the existing 128-byte LCTH header. Version 3 points to an `LCV3` block containing the launcher records and the native-script descriptor. All offsets are relative to the beginning of the bundle and are checked by both the builder and kernel.

- bundle maximum: **1 MiB**;
- allocation unit: 64 KiB, rounded up only for Flash reservation;
- native ELF maximum: 64 KiB, contained inside one Flash sector so relocation needs only one 64 KiB RAM work buffer;
- bundle checksum: FNV-1a over the exact size, with the checksum field cleared;
- v1 and v2 remain accepted unchanged.

The web flasher sends `INIT_THEME(exact_length)` first. The kernel searches the shared NWA/theme pool for enough contiguous sectors. It replies with the reserved external-Flash address only on success; otherwise it returns `THEME_STORAGE` and the browser sends no theme bytes. `SEND_THEME` is then authorized exactly once for that address and length.

The native hooks are deliberately unsandboxed, as in v2. They execute with native-app trust and should only be installed from trusted sources.
