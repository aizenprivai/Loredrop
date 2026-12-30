#!/usr/bin/env python3
"""Generates 5 crisp 64x64 Minecraft-compatible player skins for Loredrop.

Standard Minecraft 64x64 UV layout so any player-supplied Minecraft skin PNG
placed in `skins/` (PC) or `LocalState/skins/` (Xbox) works identically.
"""

import os
from PIL import Image, ImageDraw

OUT = os.path.join(os.path.dirname(__file__), "..", "assets", "textures", "skins")


def fill_rect(draw: ImageDraw.ImageDraw, x, y, w, h, color):
    draw.rectangle([x, y, x + w - 1, y + h - 1], fill=color)


def make_skin(hair, skin, eye, shirt, accent, pants, boots):
    img = Image.new("RGBA", (64, 64), (0, 0, 0, 0))
    d = ImageDraw.Draw(img)

    # Head base (8x8 faces at x=0..32, y=0..16)
    fill_rect(d, 0, 8, 32, 8, skin)
    fill_rect(d, 8, 0, 8, 8, hair)   # top of head
    fill_rect(d, 16, 0, 8, 8, skin)  # bottom
    # Hair on back, sides, and forehead fringe
    fill_rect(d, 24, 8, 8, 8, hair)  # back
    fill_rect(d, 0, 8, 8, 4, hair)   # right side
    fill_rect(d, 16, 8, 8, 4, hair)  # left side
    fill_rect(d, 8, 8, 8, 2, hair)   # forehead
    # Eyes (front face at x=8..16, y=8..16)
    d.point([(9, 12), (14, 12)], fill=(245, 245, 248, 255))
    d.point([(10, 12), (13, 12)], fill=eye)
    # Subtle mouth
    fill_rect(d, 11, 14, 2, 1, (150, 96, 78, 255))

    # Torso (x=16..40, y=16..32)
    fill_rect(d, 16, 16, 24, 16, shirt)
    # Front chest accent / belt (x=20..28, y=20..32)
    fill_rect(d, 20, 29, 8, 2, accent)
    fill_rect(d, 23, 21, 2, 6, accent)

    # Right Arm (x=40..56, y=16..32) & Left Arm (x=32..48, y=48..64)
    for ax, ay in [(40, 16), (32, 48)]:
        fill_rect(d, ax, ay, 16, 16, shirt)
        fill_rect(d, ax, ay + 11, 16, 5, skin)  # hands

    # Right Leg (x=0..16, y=16..32) & Left Leg (x=16..32, y=48..64)
    for lx, ly in [(0, 16), (16, 48)]:
        fill_rect(d, lx, ly, 16, 16, pants)
        fill_rect(d, lx, ly + 12, 16, 4, boots)

    return img


def main():
    os.makedirs(OUT, exist_ok=True)
    skins = {
        "explorer": make_skin(
            hair=(64, 42, 26, 255),
            skin=(224, 180, 146, 255),
            eye=(46, 110, 185, 255),
            shirt=(56, 134, 152, 255),
            accent=(212, 166, 72, 255),
            pants=(52, 66, 108, 255),
            boots=(68, 52, 40, 255),
        ),
        "knight": make_skin(
            hair=(92, 96, 108, 255),
            skin=(216, 174, 142, 255),
            eye=(64, 164, 112, 255),
            shirt=(136, 142, 154, 255),
            accent=(196, 48, 54, 255),
            pants=(86, 92, 104, 255),
            boots=(54, 58, 66, 255),
        ),
        "builder": make_skin(
            hair=(142, 82, 36, 255),
            skin=(232, 188, 152, 255),
            eye=(82, 62, 42, 255),
            shirt=(176, 108, 52, 255),
            accent=(240, 204, 88, 255),
            pants=(72, 86, 62, 255),
            boots=(62, 46, 32, 255),
        ),
        "frost": make_skin(
            hair=(210, 232, 248, 255),
            skin=(228, 196, 180, 255),
            eye=(72, 196, 238, 255),
            shirt=(78, 128, 178, 255),
            accent=(232, 246, 255, 255),
            pants=(50, 74, 104, 255),
            boots=(186, 204, 222, 255),
        ),
        "hollow_touched": make_skin(
            hair=(44, 46, 54, 255),
            skin=(114, 116, 124, 255),
            eye=(248, 204, 72, 255),
            shirt=(58, 60, 68, 255),
            accent=(244, 198, 68, 255),
            pants=(44, 46, 54, 255),
            boots=(32, 34, 40, 255),
        ),
    }
    for name, img in skins.items():
        img.save(os.path.join(OUT, f"{name}.png"))
    print(f"Generated {len(skins)} 64x64 Minecraft-format player skins in {os.path.normpath(OUT)}")


if __name__ == "__main__":
    main()
