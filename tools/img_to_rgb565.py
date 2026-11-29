# tools/img_to_rgb565.py
import sys
from PIL import Image

if len(sys.argv) != 3:
    print("Usage: python3 tools/img_to_rgb565.py input.png apps/settings/src/img/user.rgb565")
    sys.exit(1)

img = Image.open(sys.argv[1]).convert("RGB").resize((32, 32), Image.Resampling.LANCZOS)
out = bytearray()
for r, g, b in img.getdata():
    rgb565 = ((r & 0xF8) << 8) | ((g & 0xFC) << 3) | (b >> 3)
    out += rgb565.to_bytes(2, "little")

with open(sys.argv[2], "wb") as f:
    f.write(out)
#how to use
#run python3 tools/img_to_rgb565.py avatar.png apps/settings/src/img/your_pseudo.rgb565
