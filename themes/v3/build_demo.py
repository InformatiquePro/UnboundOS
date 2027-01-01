#!/usr/bin/env python3
"""Generate Cupertino Deck assets and build its reproducible .themes bundle."""

from __future__ import annotations

import json
import sys
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parents[2]
DEMO = Path(__file__).resolve().parent / "cupertino-deck"
sys.path.insert(0, str(ROOT))

from tools.theme_builder import build  # noqa: E402

ICONS = {
    "calculation": ("#ff9f0a", "calculator"),
    "grapher": ("#30d158", "graph"),
    "sequences": ("#bf5af2", "wave"),
    "elements": ("#64d2ff", "atom"),
    "units": ("#ffd60a", "ruler"),
    "redox": ("#0a84ff", "flask"),
    "clock": ("#f2f2f7", "clock"),
    "settings": ("#8e8e93", "gear"),
    "nwa": ("#5e5ce6", "folder"),
    "led": ("#ff453a", "lamp"),
    "uitest": ("#ff375f", "smile"),
    "solver": ("#ff375f", "equal"),
    "statistics": ("#30d158", "bars"),
    "probability": ("#ff9f0a", "bell"),
    "python": ("#636366", "terminal"),
}


def glyph(draw: ImageDraw.ImageDraw, kind: str) -> None:
    white = "#ffffff"
    if kind == "calculator":
        draw.rounded_rectangle((31, 20, 65, 76), 7, outline=white, width=5)
        draw.line((38, 37, 58, 37), fill=white, width=4)
        for y in (49, 62):
            for x in (40, 55):
                draw.ellipse((x - 3, y - 3, x + 3, y + 3), fill=white)
    elif kind in {"graph", "wave"}:
        points = [(18, 67), (33, 54), (45, 59), (58, 33), (78, 24)]
        if kind == "wave":
            points = [(14, 53), (28, 35), (43, 62), (57, 34), (72, 58), (82, 43)]
        draw.line(points, fill=white, width=6, joint="curve")
        for x, y in points:
            draw.ellipse((x - 3, y - 3, x + 3, y + 3), fill=white)
    elif kind == "atom":
        for box in ((20, 39, 76, 57), (30, 21, 66, 75), (30, 21, 66, 75)):
            draw.ellipse(box, outline=white, width=4)
        draw.ellipse((43, 43, 53, 53), fill=white)
    elif kind == "ruler":
        draw.rounded_rectangle((18, 37, 78, 59), 5, outline=white, width=5)
        for x in range(28, 72, 10):
            draw.line((x, 38, x, 47), fill=white, width=3)
    elif kind == "flask":
        draw.line((39, 20, 57, 20, 57, 37, 73, 68), fill=white, width=5)
        draw.line((39, 20, 39, 37, 23, 68), fill=white, width=5)
        draw.rounded_rectangle((23, 62, 73, 74), 6, fill=white)
    elif kind == "clock":
        draw.ellipse((18, 18, 78, 78), fill="#111114")
        draw.line((48, 48, 48, 29), fill=white, width=5)
        draw.line((48, 48, 63, 56), fill=white, width=5)
        draw.ellipse((44, 44, 52, 52), fill=white)
    elif kind == "gear":
        draw.ellipse((22, 22, 74, 74), outline=white, width=9)
        draw.ellipse((40, 40, 56, 56), fill=white)
        for x, y in ((48, 15), (48, 81), (15, 48), (81, 48)):
            draw.rectangle((x - 5, y - 9, x + 5, y + 9), fill=white)
    elif kind == "folder":
        draw.rounded_rectangle((16, 31, 80, 72), 7, fill=white)
        draw.rounded_rectangle((21, 23, 49, 40), 5, fill=white)
    elif kind == "lamp":
        draw.ellipse((26, 17, 70, 61), outline=white, width=6)
        draw.rectangle((38, 59, 58, 71), fill=white)
        draw.line((38, 77, 58, 77), fill=white, width=5)
    elif kind == "equal":
        draw.line((24, 38, 72, 38), fill=white, width=6)
        draw.line((24, 58, 72, 58), fill=white, width=6)
    elif kind == "bars":
        draw.rectangle((20, 52, 31, 74), fill=white)
        draw.rectangle((42, 38, 53, 74), fill=white)
        draw.rectangle((64, 24, 75, 74), fill=white)
    elif kind == "bell":
        draw.arc((24, 20, 72, 78), 180, 360, fill=white, width=5)
        draw.line((24, 49, 72, 49), fill=white, width=5)
        draw.ellipse((43, 73, 53, 83), fill=white)
    elif kind == "terminal":
        draw.rounded_rectangle((17, 22, 79, 74), 6, outline=white, width=5)
        draw.line((29, 42, 38, 50, 29, 58), fill=white, width=4)
        draw.line((45, 59, 66, 59), fill=white, width=4)
    else:
        draw.ellipse((19, 19, 77, 77), outline=white, width=5)
        draw.ellipse((34, 39, 40, 45), fill=white)
        draw.ellipse((56, 39, 62, 45), fill=white)
        draw.arc((31, 38, 65, 67), 15, 165, fill=white, width=4)


def generate_icons() -> None:
    destination = DEMO / "icons"
    destination.mkdir(parents=True, exist_ok=True)
    for name, (color, kind) in ICONS.items():
        image = Image.new("RGB", (96, 96), color)
        draw = ImageDraw.Draw(image)
        draw.rounded_rectangle((2, 2, 93, 93), 23, outline="#ffffff", width=2)
        glyph(draw, kind)
        image.save(destination / f"{name}.png", optimize=True)


def generate_preview() -> None:
    manifest = json.loads((DEMO / "main.json").read_text(encoding="utf-8"))
    palette = manifest["colors"]
    image = Image.new("RGB", (320, 240), palette["background"])
    shadows = Image.new("RGBA", image.size, (0, 0, 0, 0))
    shadow = ImageDraw.Draw(shadows)
    for item in manifest["launcher"]["items"]:
        x, y, width, height = item["rect"]
        radius = item["style"]["radius"]
        shadow.rounded_rectangle((x + 1, y + 3, x + width + 1, y + height + 3), radius, fill=(20, 20, 36, 36))
    image = Image.alpha_composite(image.convert("RGBA"), shadows.filter(ImageFilter.GaussianBlur(4)))
    draw = ImageDraw.Draw(image)
    font = ImageFont.load_default()
    strong = ImageFont.load_default(size=13)
    icons = manifest["icons"]
    for index, item in enumerate(manifest["launcher"]["items"]):
        x, y, width, height = item["rect"]
        style = item["style"]
        background = palette.get(style["background"], style["background"])
        draw.rounded_rectangle((x, y, x + width, y + height), style["radius"], fill=background)
        if index == 0:
            draw.rounded_rectangle((x, y, x + width, y + height), style["radius"], outline=palette["focus"], width=3)
        icon = Image.open(DEMO / icons[item["app"]]["file"]).convert("RGBA")
        icon_size = style["icon_size"]
        icon = icon.resize((icon_size, icon_size), Image.Resampling.LANCZOS)
        show_label = "label" in style["show"]
        if style["content"] == "row":
            icon_x, icon_y = x + 12, y + (height - icon_size) // 2
            label_x, label_y = icon_x + icon_size + 9, y + height // 2 - 7
        else:
            icon_x, icon_y = x + (width - icon_size) // 2, y + (7 if show_label else (height - icon_size) // 2)
            label_x, label_y = x + width // 2, y + height - 15
        image.alpha_composite(icon, (icon_x, icon_y))
        if show_label:
            label = item["app"]
            selected_font = strong if style["font"] in {"body", "title"} else font
            if style["content"] == "row":
                draw.text((label_x, label_y), label, fill=palette["text"], font=selected_font)
            else:
                box = draw.textbbox((0, 0), label, font=selected_font)
                draw.text((label_x - (box[2] - box[0]) // 2, label_y), label, fill=palette["text"], font=selected_font)
    image.convert("RGB").save(DEMO / "preview.png", optimize=True)


def main() -> None:
    generate_icons()
    generate_preview()
    output = build(DEMO / "main.json", DEMO / "cupertino-deck.themes")
    print(f"Built {output} ({output.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
