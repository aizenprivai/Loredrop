#!/usr/bin/env python3
"""Upgrades Loredrop's default 16x16 block textures with handcrafted,
hue-shifted pixel art (layered stone strata, beveled bricks, furrowed bark,
clustered leaves, faceted ores, lush grass overhangs, crystalline water,
glowing magma lava, and framed glass) while preserving the crisp 16x16 look.

Usage: python tools/upgrade_16x16_textures.py
"""

import math
import os
import random
from PIL import Image

OUT = os.path.join(os.path.dirname(__file__), "..", "assets", "textures", "block")
N = 16


def clamp(v: float) -> int:
    return max(0, min(255, int(round(v))))


def lerp_rgb(a, b, t: float):
    return (
        clamp(a[0] + (b[0] - a[0]) * t),
        clamp(a[1] + (b[1] - a[1]) * t),
        clamp(a[2] + (b[2] - a[2]) * t),
    )


def pick_palette(palette, v: float):
    """Maps 0..1 smoothly to discrete palette steps for crisp pixel art."""
    idx = max(0, min(len(palette) - 1, int(v * len(palette))))
    return palette[idx]


def tiled_value_noise(seed: int, scale_x: float = 4.0, scale_y: float = 4.0):
    """Tileable 16x16 smooth value noise in 0..1 (no harsh single-pixel TV static)."""
    rng = random.Random(seed)
    gw = max(2, int(round(N / scale_x)))
    gh = max(2, int(round(N / scale_y)))
    grid = [[rng.random() for _ in range(gw)] for _ in range(gh)]

    def sample(x: int, y: int) -> float:
        fx = (x / N) * gw
        fy = (y / N) * gh
        x0 = int(math.floor(fx)) % gw
        y0 = int(math.floor(fy)) % gh
        x1 = (x0 + 1) % gw
        y1 = (y0 + 1) % gh
        tx = fx - math.floor(fx)
        ty = fy - math.floor(fy)
        tx = tx * tx * (3.0 - 2.0 * tx)
        ty = ty * ty * (3.0 - 2.0 * ty)
        a = grid[y0][x0] * (1 - tx) + grid[y0][x1] * tx
        b = grid[y1][x0] * (1 - tx) + grid[y1][x1] * tx
        return a * (1 - ty) + b * ty

    return [[sample(x, y) for x in range(N)] for y in range(N)]


def make_layered(seed: int, palette, sx=4.0, sy=3.0, fine=0.22):
    """Cohesive stratified/organic 16x16 pixel art using a hue-shifted palette."""
    coarse = tiled_value_noise(seed, sx, sy)
    detail = tiled_value_noise(seed + 101, 2.0, 2.0)
    rng = random.Random(seed + 202)
    img = Image.new("RGBA", (N, N))
    for y in range(N):
        for x in range(N):
            v = coarse[y][x] * (1.0 - fine) + detail[y][x] * fine + rng.uniform(-0.04, 0.04)
            v = max(0.0, min(0.999, v))
            img.putpixel((x, y), pick_palette(palette, v) + (255,))
    return img


# --- Cohesive Hue-Shifted Palettes (cool deep shadows -> warm crisp highlights) ---

STONE_PAL = [
    (96, 100, 108),
    (112, 116, 122),
    (126, 129, 134),
    (138, 141, 144),
    (150, 152, 154),
]

DEEPSLATE_PAL = [
    (52, 54, 62),
    (64, 66, 76),
    (78, 80, 90),
    (92, 94, 104),
    (106, 108, 116),
]

DIRT_PAL = [
    (94, 64, 46),
    (112, 78, 54),
    (128, 92, 64),
    (142, 104, 74),
    (156, 118, 86),
]

SAND_PAL = [
    (204, 186, 138),
    (216, 200, 152),
    (226, 212, 166),
    (234, 222, 178),
    (242, 232, 192),
]

GRAVEL_PAL = [
    (88, 86, 90),
    (108, 105, 106),
    (128, 124, 122),
    (146, 140, 136),
    (166, 158, 150),
]

GRANITE_PAL = [
    (122, 82, 72),
    (142, 98, 84),
    (158, 112, 96),
    (176, 132, 114),
    (190, 154, 138),
]

DIORITE_PAL = [
    (146, 148, 156),
    (174, 176, 182),
    (198, 200, 204),
    (218, 220, 222),
    (234, 235, 236),
]

ANDESITE_PAL = [
    (102, 106, 110),
    (118, 122, 126),
    (132, 136, 138),
    (146, 148, 150),
    (160, 162, 164),
]

CLAY_PAL = [
    (136, 144, 158),
    (150, 158, 172),
    (162, 170, 184),
    (176, 184, 196),
]

SNOW_PAL = [
    (218, 230, 242),
    (232, 241, 250),
    (242, 248, 255),
    (250, 253, 255),
]


def stone():
    return make_layered(11, STONE_PAL, sx=5.5, sy=2.5, fine=0.22)


def deepslate():
    return make_layered(12, DEEPSLATE_PAL, sx=6.0, sy=2.2, fine=0.25)


def dirt():
    img = make_layered(13, DIRT_PAL, sx=3.5, sy=3.5, fine=0.35)
    # Add subtle pebble specks for tactile depth
    rng = random.Random(133)
    for _ in range(10):
        px, py = rng.randrange(N), rng.randrange(N)
        img.putpixel((px, py), (150, 138, 126, 255))
        img.putpixel((px, (py + 1) % N), (84, 56, 40, 255))
    return img


def grass_block_top():
    # Crisp greyscale lush blade texture (tinted by biome & season in shader!)
    pal = [(134, 134, 134), (154, 154, 154), (174, 174, 174), (192, 192, 192), (210, 210, 210)]
    return make_layered(14, pal, sx=3.0, sy=3.0, fine=0.38)


def grass_block_side():
    img = dirt()
    overhang = [3, 4, 5, 4, 3, 4, 6, 5, 3, 4, 5, 4, 3, 5, 4, 3]
    blade_pal = [
        (72, 124, 46),
        (92, 150, 56),
        (110, 172, 66),
        (132, 192, 80),
    ]
    rng = random.Random(15)
    for x in range(N):
        d = overhang[x]
        # Subtle shadow right under the grass lip
        if d < N:
            r, g, b, _ = img.getpixel((x, d))
            img.putpixel((x, d), (clamp(r * 0.72), clamp(g * 0.72), clamp(b * 0.72), 255))
        for y in range(d):
            if y == 0:
                c = blade_pal[3 if (x + rng.randint(0, 1)) % 2 == 0 else 2]
            elif y == d - 1:
                c = blade_pal[0]
            else:
                c = blade_pal[1 if (x + y) % 2 == 0 else 2]
            img.putpixel((x, y), c + (255,))
    return img


def grass_block_snow():
    img = dirt()
    overhang = [4, 5, 5, 4, 3, 5, 6, 5, 4, 4, 6, 5, 4, 5, 4, 4]
    for x in range(N):
        d = overhang[x]
        if d < N:
            r, g, b, _ = img.getpixel((x, d))
            img.putpixel((x, d), (clamp(r * 0.75), clamp(g * 0.75), clamp(b * 0.78), 255))
        for y in range(d):
            c = SNOW_PAL[3] if y == 0 else (SNOW_PAL[0] if y == d - 1 else SNOW_PAL[2])
            img.putpixel((x, y), c + (255,))
    return img


def cobblestone():
    """Beveled interlocking rounded stones with crisp mortar crevices."""
    rng = random.Random(20)
    seeds = [
        (2.5, 2.5, 0), (8.0, 2.0, 1), (13.5, 3.0, 2),
        (1.5, 7.5, 2), (6.5, 7.0, 0), (12.0, 8.0, 1),
        (3.5, 13.0, 1), (9.5, 12.5, 2), (14.5, 13.5, 0),
    ]
    img = Image.new("RGBA", (N, N))
    for y in range(N):
        for x in range(N):
            dists = []
            for sx, sy, tone in seeds:
                dx = min(abs(x - sx), N - abs(x - sx))
                dy = min(abs(y - sy), N - abs(y - sy))
                dists.append((math.hypot(dx, dy), tone, sy))
            dists.sort(key=lambda t: t[0])
            edge = (dists[1][0] - dists[0][0]) < 0.85
            if edge:
                c = (62, 66, 74)
            else:
                base = STONE_PAL[1 + dists[0][1]]
                # Top-left bevel highlight on each stone
                dy_top = (y - dists[0][2]) % N
                if dy_top > N / 2:
                    dy_top -= N
                shift = 12 if dy_top < -0.5 else (-10 if dy_top > 1.2 else 0)
                jit = rng.randint(-5, 5)
                c = (clamp(base[0] + shift + jit), clamp(base[1] + shift + jit), clamp(base[2] + shift + jit))
            img.putpixel((x, y), c + (255,))
    return img


def bricks(pal, mortar, seed=30, mossy=False, cracked=False):
    """Beveled 2-row running-bond stone/deepslate bricks."""
    rng = random.Random(seed)
    img = Image.new("RGBA", (N, N))
    for y in range(N):
        row = y // 8
        ly = y % 8
        offset = 0 if row % 2 == 0 else 8
        for x in range(N):
            lx = (x + offset) % 8
            if ly == 0 or lx == 0:
                c = mortar
            elif ly == 1 or lx == 1:
                # Top/left crisp highlight
                c = pal[-1]
            elif ly == 7 or lx == 7:
                # Bottom/right bevel shadow
                c = pal[0]
            else:
                c = pal[2 if (x + y + rng.randint(0, 1)) % 3 else 1]
            if mossy and (ly <= 1 or lx <= 1) and rng.random() < 0.42:
                c = rng.choice([(76, 118, 54), (96, 142, 64), (58, 96, 44)])
            img.putpixel((x, y), c + (255,))
    if cracked:
        for px, py in [(3, 3), (4, 4), (5, 4), (6, 5), (11, 10), (12, 11), (12, 12), (13, 13)]:
            img.putpixel((px, py), mortar + (255,))
    return img


def wood_planks(pal, seed=40):
    """4 horizontal planks with beveled edges, subtle wood grain, and nail dots."""
    rng = random.Random(seed)
    img = Image.new("RGBA", (N, N))
    joints = [4, 11, 2, 9]
    for y in range(N):
        plank = y // 4
        ly = y % 4
        for x in range(N):
            if ly == 0 or x == joints[plank]:
                c = pal[0]
            elif ly == 1:
                c = pal[3 if (x + plank) % 4 != 0 else 2]
            elif ly == 3:
                c = pal[1]
            else:
                c = pal[2 if rng.random() > 0.25 else 3]
            img.putpixel((x, y), c + (255,))
    return img


def wood_log(bark_pal, seed=50, birch=False):
    """Vertical furrowed tree bark (or crisp white/black birch bark)."""
    rng = random.Random(seed)
    img = Image.new("RGBA", (N, N))
    if birch:
        for y in range(N):
            for x in range(N):
                c = bark_pal[2 if rng.random() > 0.25 else 1]
                img.putpixel((x, y), c + (255,))
        for bx, by, bw in [(2, 3, 4), (10, 6, 4), (4, 11, 5), (11, 13, 3), (1, 14, 3)]:
            for dx in range(bw):
                img.putpixel(((bx + dx) % N, by), (52, 54, 58, 255))
                if dx in (1, 2):
                    img.putpixel(((bx + dx) % N, (by + 1) % N), (110, 112, 116, 255))
        return img
    col_bias = [rng.choice([0, 1, 2, 1]) for _ in range(N)]
    for y in range(N):
        for x in range(N):
            furrow = (x % 4 == 0) or (x % 4 == 2 and (y + x) % 5 == 0)
            if furrow:
                c = bark_pal[0]
            else:
                idx = min(len(bark_pal) - 1, col_bias[x] + (1 if (y + x) % 4 == 0 else 0))
                c = bark_pal[idx]
            img.putpixel((x, y), c + (255,))
    return img


def wood_log_top(bark_pal, heart_pal):
    """Concentric wood rings inside a crisp bark rim."""
    img = Image.new("RGBA", (N, N))
    for y in range(N):
        for x in range(N):
            if x in (0, 15) or y in (0, 15):
                c = bark_pal[0 if (x + y) % 2 == 0 else 1]
            elif x in (1, 14) or y in (1, 14):
                c = bark_pal[2]
            else:
                r = math.hypot(x - 7.5, y - 7.5)
                ring = int(r * 1.15) % 2
                c = heart_pal[1 if ring == 0 else 3]
                if r < 1.8:
                    c = heart_pal[0]
            img.putpixel((x, y), c + (255,))
    return img


def leaves(seed: int):
    """Clustered 16x16 foliage with crisp alpha holes and multi-tone depth (greyscale for biome/season tinting)."""
    rng = random.Random(seed)
    img = Image.new("RGBA", (N, N), (0, 0, 0, 0))
    # Draw overlapping 3x3 leaf clusters
    clusters = [
        (2, 2), (7, 1), (12, 3), (4, 6), (10, 7), (14, 8),
        (1, 11), (6, 12), (12, 13), (8, 5), (3, 14), (14, 1),
    ]
    for cx, cy in clusters:
        tone = rng.choice([155, 178, 202, 224])
        for dy in range(-1, 2):
            for dx in range(-1, 2):
                if abs(dx) + abs(dy) == 2 and rng.random() < 0.45:
                    continue
                px, py = (cx + dx) % N, (cy + dy) % N
                shade = tone + (14 if dy < 0 else (-18 if dy > 0 else 0))
                s = clamp(shade)
                img.putpixel((px, py), (s, s, s, 255))
    return img


def ore_block(base_fn, gem_pal, seed: int):
    """Hand-shaped faceted ore clusters embedded in stone/deepslate with dark crevice rims."""
    img = base_fn()
    rng = random.Random(seed)
    clusters = [(3, 4), (10, 3), (6, 10), (12, 11)]
    for cx, cy in clusters:
        pts = [(cx, cy), (cx + 1, cy), (cx, cy + 1), (cx + 1, cy + 1)]
        if rng.random() < 0.65:
            pts.append((cx + rng.choice([-1, 2]), cy + rng.choice([0, 1])))
        # Subtle dark rim underneath
        for px, py in pts:
            rx, ry = px % N, (py + 1) % N
            r, g, b, _ = img.getpixel((rx, ry))
            img.putpixel((rx, ry), (clamp(r * 0.72), clamp(g * 0.72), clamp(b * 0.72), 255))
        # Faceted ore pixels
        for i, (px, py) in enumerate(pts):
            c = gem_pal[2] if i == 0 else (gem_pal[1] if i < 3 else gem_pal[0])
            img.putpixel((px % N, py % N), c + (255,))
    return img


def water_still():
    """Crystalline translucent wavy water."""
    img = Image.new("RGBA", (N, N))
    for y in range(N):
        for x in range(N):
            wave = math.sin((x / N) * math.tau * 2.0 + y * 0.55) * 0.5 + 0.5
            ripple = math.cos((y / N) * math.tau + x * 0.4) * 0.5 + 0.5
            t = wave * 0.6 + ripple * 0.4
            c = lerp_rgb((36, 98, 198), (94, 174, 245), t)
            img.putpixel((x, y), c + (188,))
    return img


def lava_still():
    """Glowing molten lava with bright yellow-white magma veins and dark crust."""
    n = tiled_value_noise(77, 4.0, 4.0)
    pal = [(158, 34, 14), (206, 68, 18), (238, 118, 28), (252, 184, 54), (255, 236, 138)]
    img = Image.new("RGBA", (N, N))
    for y in range(N):
        for x in range(N):
            img.putpixel((x, y), pick_palette(pal, n[y][x]) + (255,))
    return img


def glass():
    """Crisp framed glass with subtle diagonal sheen."""
    img = Image.new("RGBA", (N, N), (210, 235, 248, 24))
    for i in range(N):
        for x, y in [(i, 0), (i, 15), (0, i), (15, i)]:
            img.putpixel((x, y), (195, 224, 240, 225))
    for x, y in [(3, 3), (4, 2), (2, 4), (11, 12), (12, 11)]:
        img.putpixel((x, y), (240, 252, 255, 190))
    return img


def obsidian():
    pal = [(18, 14, 28), (28, 20, 44), (44, 30, 68), (68, 44, 102), (96, 64, 138)]
    return make_layered(96, pal, sx=3.5, sy=3.5, fine=0.35)


def sandstone(top=False, bottom=False, chiseled=False, cut=False):
    if top:
        return make_layered(61, SAND_PAL, sx=4.0, sy=4.0, fine=0.25)
    if bottom:
        return make_layered(62, SAND_PAL[:4], sx=3.5, sy=3.5, fine=0.35)
    img = make_layered(63, SAND_PAL, sx=6.0, sy=2.0, fine=0.18)
    for x in range(N):
        img.putpixel((x, 0), SAND_PAL[4] + (255,))
        img.putpixel((x, 3), SAND_PAL[0] + (255,))
        if cut:
            img.putpixel((x, 8), SAND_PAL[0] + (255,))
            img.putpixel((x, 9), SAND_PAL[4] + (255,))
    if chiseled:
        # Ancient Builders geometric glyph
        for i in range(4, 12):
            img.putpixel((i, 5), (168, 144, 96, 255))
            img.putpixel((i, 12), (168, 144, 96, 255))
            img.putpixel((4, i), (168, 144, 96, 255))
            img.putpixel((11, i), (168, 144, 96, 255))
        for x, y in [(7, 8), (8, 8), (7, 9), (8, 9)]:
            img.putpixel((x, y), (242, 204, 92, 255))
    return img


def lore_tablet(top=False):
    img = bricks(DEEPSLATE_PAL, (38, 40, 48), seed=88)
    if top:
        for i in range(3, 13):
            img.putpixel((i, 3), (220, 182, 76, 255))
            img.putpixel((i, 12), (220, 182, 76, 255))
            img.putpixel((3, i), (220, 182, 76, 255))
            img.putpixel((12, i), (220, 182, 76, 255))
    else:
        # Glowing golden Builders rune script
        for row in (4, 7, 10):
            for x in range(3, 13):
                if (x + row) % 3 != 0:
                    img.putpixel((x, row), (246, 210, 96, 255))
    return img


def main():
    os.makedirs(OUT, exist_ok=True)
    oak_bark = [(76, 54, 34), (96, 70, 44), (114, 84, 54), (130, 98, 64)]
    oak_heart = [(140, 108, 66), (166, 132, 84), (186, 152, 98), (202, 168, 112)]
    spruce_bark = [(48, 34, 22), (62, 44, 28), (76, 54, 36), (90, 66, 44)]
    spruce_heart = [(96, 68, 42), (114, 82, 52), (132, 96, 62), (148, 110, 74)]
    birch_bark = [(192, 194, 196), (218, 220, 220), (236, 236, 234)]
    birch_heart = [(178, 162, 122), (198, 182, 138), (214, 200, 154), (228, 214, 168)]

    upgraded = {
        "stone": stone,
        "cobblestone": cobblestone,
        "dirt": dirt,
        "grass_block_top": grass_block_top,
        "grass_block_side": grass_block_side,
        "grass_block_snow": grass_block_snow,
        "sand": lambda: make_layered(16, SAND_PAL, sx=5.0, sy=3.0, fine=0.22),
        "gravel": lambda: make_layered(17, GRAVEL_PAL, sx=2.5, sy=2.5, fine=0.45),
        "clay": lambda: make_layered(18, CLAY_PAL, sx=4.5, sy=3.5, fine=0.20),
        "granite": lambda: make_layered(19, GRANITE_PAL, sx=3.5, sy=3.0, fine=0.35),
        "diorite": lambda: make_layered(21, DIORITE_PAL, sx=3.0, sy=3.0, fine=0.42),
        "andesite": lambda: make_layered(22, ANDESITE_PAL, sx=4.0, sy=3.0, fine=0.30),
        "deepslate": deepslate,
        "deepslate_top": lambda: make_layered(23, DEEPSLATE_PAL, sx=3.5, sy=3.5, fine=0.28),
        "snow": lambda: make_layered(24, SNOW_PAL, sx=4.5, sy=4.0, fine=0.20),
        "ice": lambda: make_layered(25, [(136, 188, 238), (156, 206, 248), (178, 222, 255), (206, 236, 255)], sx=5.0, sy=2.5, fine=0.18),
        "oak_log": lambda: wood_log(oak_bark, 51),
        "oak_log_top": lambda: wood_log_top(oak_bark, oak_heart),
        "oak_planks": lambda: wood_planks(oak_heart, 52),
        "spruce_log": lambda: wood_log(spruce_bark, 53),
        "spruce_log_top": lambda: wood_log_top(spruce_bark, spruce_heart),
        "spruce_planks": lambda: wood_planks(spruce_heart, 54),
        "birch_log": lambda: wood_log(birch_bark, 55, birch=True),
        "birch_log_top": lambda: wood_log_top([(170, 172, 174), (210, 212, 212), (232, 234, 232)], birch_heart),
        "birch_planks": lambda: wood_planks(birch_heart, 56),
        "oak_leaves": lambda: leaves(61),
        "spruce_leaves": lambda: leaves(62),
        "birch_leaves": lambda: leaves(63),
        "stone_bricks": lambda: bricks(STONE_PAL, (72, 76, 84), seed=71),
        "mossy_stone_bricks": lambda: bricks(STONE_PAL, (66, 76, 68), seed=72, mossy=True),
        "cracked_stone_bricks": lambda: bricks(STONE_PAL, (68, 72, 80), seed=73, cracked=True),
        "deepslate_bricks": lambda: bricks(DEEPSLATE_PAL, (36, 38, 46), seed=74),
        "cracked_deepslate_bricks": lambda: bricks(DEEPSLATE_PAL, (36, 38, 46), seed=75, cracked=True),
        "sandstone": lambda: sandstone(),
        "sandstone_top": lambda: sandstone(top=True),
        "sandstone_bottom": lambda: sandstone(bottom=True),
        "cut_sandstone": lambda: sandstone(cut=True),
        "chiseled_sandstone": lambda: sandstone(chiseled=True),
        "lore_tablet_side": lambda: lore_tablet(False),
        "lore_tablet_top": lambda: lore_tablet(True),
        "water_still": water_still,
        "lava_still": lava_still,
        "glass": glass,
        "obsidian": obsidian,
        "coal_ore": lambda: ore_block(stone, [(28, 28, 32), (46, 46, 52), (66, 66, 74)], 81),
        "iron_ore": lambda: ore_block(stone, [(168, 128, 102), (204, 166, 138), (232, 202, 174)], 82),
        "copper_ore": lambda: ore_block(stone, [(188, 96, 56), (222, 126, 78), (94, 178, 146)], 83),
        "gold_ore": lambda: ore_block(stone, [(204, 146, 26), (242, 198, 48), (255, 236, 118)], 84),
        "diamond_ore": lambda: ore_block(stone, [(44, 178, 196), (86, 224, 238), (176, 250, 255)], 85),
        "emerald_ore": lambda: ore_block(stone, [(24, 152, 68), (58, 212, 104), (156, 252, 184)], 86),
        "lapis_ore": lambda: ore_block(stone, [(28, 64, 158), (52, 102, 216), (118, 166, 250)], 87),
        "deepslate_coal_ore": lambda: ore_block(deepslate, [(22, 22, 26), (40, 40, 46), (60, 60, 68)], 91),
        "deepslate_iron_ore": lambda: ore_block(deepslate, [(168, 128, 102), (204, 166, 138), (232, 202, 174)], 92),
        "deepslate_copper_ore": lambda: ore_block(deepslate, [(188, 96, 56), (222, 126, 78), (94, 178, 146)], 93),
        "deepslate_gold_ore": lambda: ore_block(deepslate, [(204, 146, 26), (242, 198, 48), (255, 236, 118)], 94),
        "deepslate_diamond_ore": lambda: ore_block(deepslate, [(44, 178, 196), (86, 224, 238), (176, 250, 255)], 95),
        "deepslate_emerald_ore": lambda: ore_block(deepslate, [(24, 152, 68), (58, 212, 104), (156, 252, 184)], 96),
        "deepslate_lapis_ore": lambda: ore_block(deepslate, [(28, 64, 158), (52, 102, 216), (118, 166, 250)], 97),
        "white_wool": lambda: make_layered(98, [(216, 214, 210), (228, 226, 222), (238, 237, 233), (246, 245, 242)], sx=3.0, sy=3.0, fine=0.30),
    }

    for name, fn in upgraded.items():
        fn().save(os.path.join(OUT, f"{name}.png"))
    print(f"Upgraded {len(upgraded)} 16x16 default block textures in {os.path.normpath(OUT)}")


if __name__ == "__main__":
    main()
