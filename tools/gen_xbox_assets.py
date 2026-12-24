"""Generate Loredrop-branded UWP visual tile assets for xbox/Assets/."""

from pathlib import Path
from PIL import Image, ImageDraw

OUT_DIR = Path(__file__).resolve().parent.parent / "xbox" / "Assets"
OUT_DIR.mkdir(parents=True, exist_ok=True)

ASSETS = {
    "StoreLogo.png": (50, 50),
    "Square44x44Logo.png": (44, 44),
    "Square150x150Logo.png": (150, 150),
    "Wide310x150Logo.png": (310, 150),
    "SplashScreen.png": (620, 300),
}


def make_tile(width: int, height: int) -> Image.Image:
    img = Image.new("RGBA", (width, height), (27, 36, 48, 255))
    draw = ImageDraw.Draw(img)

    # Subtle horizon gradient
    for y in range(height):
        t = y / max(1, height - 1)
        r = int(24 + 18 * t)
        g = int(34 + 26 * t)
        b = int(48 + 30 * t)
        draw.line([(0, y), (width, y)], fill=(r, g, b, 255))

    # Voxel grass/stone emblem centered
    cx, cy = width // 2, height // 2
    size = max(12, int(min(width, height) * 0.42))
    half = size // 2
    x0, y0 = cx - half, cy - half
    x1, y1 = cx + half, cy + half

    # Stone/dirt body
    draw.rectangle([x0, y0, x1, y1], fill=(122, 92, 66, 255), outline=(20, 26, 34, 255), width=max(1, size // 20))
    # Grass top cap
    cap_h = max(3, int(size * 0.30))
    draw.rectangle([x0 + 1, y0 + 1, x1 - 1, y0 + cap_h], fill=(104, 168, 72, 255))
    # Golden lore rune accent in center
    rune_r = max(2, size // 8)
    draw.rectangle(
        [cx - rune_r, cy - rune_r + cap_h // 3, cx + rune_r, cy + rune_r + cap_h // 3],
        fill=(242, 204, 92, 255),
    )

    return img


def main() -> None:
    for filename, (w, h) in ASSETS.items():
        path = OUT_DIR / filename
        make_tile(w, h).save(path, "PNG")
        print(f"Generated {path} ({w}x{h})")


if __name__ == "__main__":
    main()
