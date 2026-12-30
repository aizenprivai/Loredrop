#!/usr/bin/env python3
"""Handcrafted 16x16 pixel-art block textures for Loredrop.

Uses explicit 16x16 pixel-art pattern matrices and crisp micro-contrast shading
(no blurry value-noise blobs) for an authentic, iconic 16x16 voxel look.

Usage: python tools/upgrade_16x16_textures.py
"""

import os
import random
from PIL import Image

OUT = os.path.join(os.path.dirname(__file__), "..", "assets", "textures", "block")
N = 16


def clamp(v: float) -> int:
    return max(0, min(255, int(round(v))))


def from_grid(rows, palette):
    """Builds a crisp 16x16 RGBA Image from 16 strings of 16 palette keys."""
    assert len(rows) == 16, f"expected 16 rows, got {len(rows)}"
    img = Image.new("RGBA", (N, N))
    for y, row in enumerate(rows):
        assert len(row) == 16, f"row {y} has len {len(row)}"
        for x, ch in enumerate(row):
            col = palette[ch]
            if len(col) == 3:
                col = col + (255,)
            img.putpixel((x, y), col)
    return img


# =============================================================================
# 1. STONE, DEEPSLATE, COBBLESTONE, BRICKS (Explicit 16x16 Pixel-Art Matrices)
# =============================================================================

STONE_GRID = [
    "2223322112223222",
    "2333221122333221",
    "1222212223322112",
    "1122333222211222",
    "2223332211222233",
    "2332221122233332",
    "2211222233322211",
    "1222332222112222",
    "2233322112223322",
    "3322112223332221",
    "2212223322211222",
    "1222333221122233",
    "2233221122233222",
    "2322112233322112",
    "1122233222112222",
    "2223322122223321",
]

STONE_PAL = {
    "0": (92, 92, 96),
    "1": (110, 111, 114),
    "2": (126, 127, 129),
    "3": (142, 143, 145),
    "4": (158, 159, 160),
}

DEEPSLATE_GRID = [
    "1122211001122211",
    "0112332110112321",
    "0011221100011210",
    "1122332211223321",
    "2233221101122210",
    "1122110011223211",
    "0112221122332100",
    "1223322112211011",
    "1122110011222112",
    "0011221122332210",
    "1122332111221101",
    "2233221001122211",
    "1122110112233210",
    "0112221122321100",
    "1223322111221011",
    "1122211001122110",
]

DEEPSLATE_PAL = {
    "0": (54, 55, 62),
    "1": (68, 70, 78),
    "2": (82, 84, 93),
    "3": (98, 100, 109),
}

# Authentic interlocking cobblestone with dark mortar (0), shadow (1), mid (2), light (3), highlight (4)
COBBLE_GRID = [
    "0333200443320033",
    "3432210332210343",
    "3222110222110221",
    "2111100011100110",
    "0000033300033000",
    "3320343220343320",
    "2210322210322210",
    "1100211100211100",
    "0033000033000033",
    "0343320343320342",
    "0322210322210221",
    "0211100111100110",
    "0000003330000000",
    "3332034322033320",
    "2221032211022210",
    "1110011110011100",
]

COBBLE_PAL = {
    "0": (68, 69, 72),
    "1": (98, 100, 104),
    "2": (124, 126, 130),
    "3": (146, 148, 152),
    "4": (168, 170, 173),
}

DIRT_GRID = [
    "2123212212322121",
    "1222121322121222",
    "2312222121223122",
    "2122421222122213",
    "1221222312212221",
    "2232122122321232",
    "3122213221222122",
    "2212322122142212",
    "1222122231221223",
    "2321221222212321",
    "2122312212322122",
    "1242221321221221",
    "2212122222123212",
    "3221232112221223",
    "2122212223122122",
    "1231223121221321",
]

DIRT_PAL = {
    "1": (106, 74, 48),
    "2": (128, 92, 62),
    "3": (146, 108, 76),
    "4": (152, 146, 138),  # crisp tiny stone pebble
}

GRASS_TOP_GRID = [
    "2321233212322312",
    "3213221323213223",
    "2132312232132132",
    "1322132312321321",
    "2231321231232213",
    "3123213223123122",
    "2312322132212313",
    "1232132321323122",
    "2321321232132231",
    "3123223123213123",
    "2231232212322312",
    "1322312321231231",
    "2132132132312322",
    "3213223213223123",
    "2321312322132231",
    "1232231231221322",
]

GRASS_TOP_PAL = {
    "1": (132, 132, 132),
    "2": (162, 162, 162),
    "3": (194, 194, 194),
}


def grass_block_side():
    img = from_grid(DIRT_GRID, DIRT_PAL)
    # Crisp uneven grass blades hanging over the dirt
    overhang = [3, 4, 5, 3, 2, 4, 5, 4, 3, 5, 4, 3, 2, 4, 5, 3]
    blade_light = (132, 192, 74)
    blade_mid = (104, 164, 58)
    blade_dark = (78, 132, 44)
    blade_tip = (64, 112, 36)
    for x in range(N):
        d = overhang[x]
        # Crisp 1px shadow cast on dirt right under the grass edge
        if d < N:
            r, g, b, _ = img.getpixel((x, d))
            img.putpixel((x, d), (clamp(r * 0.68), clamp(g * 0.68), clamp(b * 0.68), 255))
        for y in range(d):
            if y == 0:
                c = blade_light if (x % 3 != 0) else blade_mid
            elif y == d - 1:
                c = blade_tip if (x % 2 == 0) else blade_dark
            else:
                c = blade_mid if ((x + y) % 2 == 0) else blade_dark
            img.putpixel((x, y), c + (255,))
    return img


def grass_block_snow():
    img = from_grid(DIRT_GRID, DIRT_PAL)
    overhang = [4, 5, 5, 3, 3, 5, 6, 4, 3, 5, 5, 4, 3, 5, 4, 4]
    for x in range(N):
        d = overhang[x]
        if d < N:
            r, g, b, _ = img.getpixel((x, d))
            img.putpixel((x, d), (clamp(r * 0.72), clamp(g * 0.72), clamp(b * 0.76), 255))
        for y in range(d):
            if y == 0:
                c = (248, 252, 255)
            elif y == d - 1:
                c = (204, 220, 236)
            else:
                c = (232, 242, 252) if (x + y) % 2 == 0 else (222, 234, 246)
            img.putpixel((x, y), c + (255,))
    return img


# Crisp 4-row beveled planks (0=seam, 1=shadow, 2=mid, 3=grain, 4=top bevel)
PLANKS_GRID = [
    "0000000000000000",
    "4434444044434444",
    "2322322022322322",
    "1121112012111121",
    "0000000000000000",
    "4440443444443444",
    "2230232223222232",
    "1210111211121112",
    "0000000000000000",
    "4344444434044434",
    "2223223222023222",
    "1121111211011211",
    "0000000000000000",
    "4443404443444443",
    "2322202232232222",
    "1112101211112111",
]

OAK_PLANK_PAL = {
    "0": (106, 78, 44),
    "1": (144, 112, 68),
    "2": (166, 132, 82),
    "3": (182, 148, 96),
    "4": (196, 162, 108),
}

SPRUCE_PLANK_PAL = {
    "0": (66, 44, 24),
    "1": (94, 66, 38),
    "2": (112, 80, 48),
    "3": (126, 92, 56),
    "4": (140, 104, 66),
}

BIRCH_PLANK_PAL = {
    "0": (148, 134, 96),
    "1": (186, 172, 128),
    "2": (204, 190, 144),
    "3": (218, 206, 158),
    "4": (232, 220, 174),
}

# Vertical furrowed bark
BARK_GRID = [
    "0231012202310121",
    "0221023201210232",
    "1120022101221221",
    "0231012112310121",
    "0221123202210232",
    "0121022101200221",
    "1232012102310121",
    "0221023202211232",
    "0121022101210221",
    "0231112002320121",
    "0221023102210232",
    "1120022111210221",
    "0231012102310120",
    "0221023202210231",
    "0121022101210221",
    "1232012102320121",
]

OAK_BARK_PAL = {
    "0": (68, 48, 28),
    "1": (88, 64, 38),
    "2": (108, 80, 48),
    "3": (126, 96, 60),
}

SPRUCE_BARK_PAL = {
    "0": (40, 26, 16),
    "1": (56, 38, 24),
    "2": (72, 50, 32),
    "3": (88, 64, 42),
}

BIRCH_BARK_GRID = [
    "2223221222322221",
    "2322222212223222",
    "2000122322222222",
    "2112222222000012",
    "2222322222111222",
    "3222222122222232",
    "2200122223222222",
    "2212222222220001",
    "2222232212221122",
    "2322222222222222",
    "1220000122322223",
    "2221112222222122",
    "2222222200012222",
    "3222122211222232",
    "2223222222220012",
    "2122223221221222",
]

BIRCH_BARK_PAL = {
    "0": (46, 48, 52),
    "1": (132, 134, 138),
    "2": (218, 220, 218),
    "3": (238, 238, 236),
}

# Crisp 16x16 blocky leaf clusters (greyscale for biome/season tinting; '.' = alpha 0)
LEAVES_GRID = [
    "321.2321.3212.23",
    "2112321122111232",
    "1.2321.231.23211",
    "23211232112321.2",
    "321.2321.3211232",
    "11232112321.2321",
    ".2321.232123211.",
    "2321123211211232",
    "321.2321.2321.21",
    "2123211232112321",
    "1.321.2321.2321.",
    "2321123212321123",
    "321.23211211.232",
    "112321.232123211",
    ".2321232112321.2",
    "23211211.2321123",
]

LEAVES_PAL = {
    ".": (0, 0, 0, 0),
    "1": (118, 118, 118, 255),
    "2": (166, 166, 166, 255),
    "3": (212, 212, 212, 255),
}

# Crisp running-bond beveled bricks
BRICKS_GRID = [
    "0000000000000000",
    "0444444104444441",
    "0433232104323321",
    "0423322104232231",
    "0432232104323221",
    "0422322104232321",
    "0423221104223211",
    "0111111101111111",
    "0000000000000000",
    "4441044444410444",
    "3221043233210433",
    "2321042322310422",
    "3221043232210432",
    "2231042323210423",
    "2111042232110422",
    "1111011111110111",
]

STONE_BRICK_PAL = {
    "0": (70, 72, 76),
    "1": (98, 100, 104),
    "2": (122, 124, 128),
    "3": (136, 138, 142),
    "4": (154, 156, 160),
}

DEEPSLATE_BRICK_PAL = {
    "0": (34, 35, 42),
    "1": (54, 56, 64),
    "2": (70, 72, 82),
    "3": (82, 84, 94),
    "4": (98, 100, 110),
}


def log_top(bark_pal, heart_pal):
    img = Image.new("RGBA", (N, N))
    for y in range(N):
        for x in range(N):
            if x in (0, 15) or y in (0, 15):
                c = bark_pal["0" if (x + y) % 2 == 0 else "1"]
            elif x in (1, 14) or y in (1, 14):
                c = bark_pal["2"]
            else:
                d = max(abs(x - 7.5), abs(y - 7.5))
                if d < 1.6:
                    c = heart_pal["0"]
                elif int(d) % 2 == 0:
                    c = heart_pal["2"]
                else:
                    c = heart_pal["4"]
            img.putpixel((x, y), c + (255,))
    return img


# Distinct JAPPA-inspired 16x16 ore cluster masks (0=stone, 1=rim, 2=dark ore, 3=mid ore, 4=bright gem)
ORE_MASKS = {
    "coal": [
        (3, 3), (4, 3), (3, 4), (4, 4), (5, 4),
        (10, 2), (11, 2), (10, 3), (11, 3), (12, 3),
        (6, 9), (7, 9), (5, 10), (6, 10), (7, 10), (6, 11),
        (11, 11), (12, 11), (11, 12), (12, 12), (13, 12),
    ],
    "iron": [
        (2, 3), (3, 3), (4, 3), (3, 4),
        (9, 4), (10, 4), (11, 4), (12, 4), (10, 5), (11, 5),
        (4, 9), (5, 9), (6, 9), (5, 10), (6, 10),
        (10, 11), (11, 11), (12, 11), (11, 12),
    ],
    "copper": [
        (3, 2), (4, 2), (3, 3), (4, 3), (5, 3),
        (10, 4), (11, 4), (10, 5), (11, 5), (12, 5),
        (3, 10), (4, 10), (5, 10), (4, 11), (5, 11),
        (9, 11), (10, 11), (11, 12), (10, 12),
    ],
    "gold": [
        (3, 3), (4, 3), (4, 4), (5, 4),
        (10, 3), (11, 3), (10, 4), (11, 4),
        (4, 9), (5, 9), (4, 10), (5, 10), (6, 10),
        (10, 10), (11, 10), (11, 11), (12, 11),
    ],
    "diamond": [
        (3, 3), (4, 3), (3, 4), (4, 4),
        (11, 3), (12, 3), (11, 4),
        (6, 8), (7, 8), (6, 9), (7, 9),
        (11, 11), (12, 11), (11, 12), (12, 12),
        (2, 12), (3, 12), (3, 13),
    ],
    "emerald": [
        (4, 2), (3, 3), (4, 3), (5, 3), (4, 4),
        (11, 5), (10, 6), (11, 6), (12, 6), (11, 7),
        (5, 11), (4, 12), (5, 12), (6, 12), (5, 13),
    ],
    "lapis": [
        (3, 3), (4, 3), (5, 3), (3, 4), (4, 4),
        (10, 3), (11, 3), (10, 4), (11, 4), (12, 4),
        (5, 8), (6, 8), (7, 8), (5, 9), (6, 9),
        (10, 11), (11, 11), (9, 12), (10, 12), (11, 12),
    ],
}

ORE_COLORS = {
    "coal": [(28, 28, 32), (46, 46, 52), (68, 68, 76)],
    "iron": [(176, 134, 106), (212, 174, 146), (240, 214, 186)],
    "copper": [(192, 98, 58), (228, 128, 76), (86, 186, 152)],
    "gold": [(204, 144, 24), (246, 202, 48), (255, 244, 138)],
    "diamond": [(36, 176, 198), (78, 232, 244), (196, 255, 255)],
    "emerald": [(18, 154, 62), (52, 218, 100), (168, 255, 194)],
    "lapis": [(24, 62, 158), (48, 104, 224), (128, 178, 255)],
}


def make_ore(base_img: Image.Image, kind: str) -> Image.Image:
    img = base_img.copy()
    pts = ORE_MASKS[kind]
    dark, mid, bright = ORE_COLORS[kind]
    pts_set = set(pts)
    # Dark stone recess rim directly beneath ore pixels
    for px, py in pts:
        below = (px, (py + 1) % N)
        if below not in pts_set:
            r, g, b, _ = img.getpixel(below)
            img.putpixel(below, (clamp(r * 0.72), clamp(g * 0.72), clamp(b * 0.72), 255))
    # Crisp faceted ore pixels
    for i, (px, py) in enumerate(pts):
        has_above = (px, (py - 1) % N) in pts_set
        has_left = ((px - 1) % N, py) in pts_set
        if not has_above and not has_left:
            c = bright
        elif i % 3 == 0:
            c = dark
        else:
            c = mid
        img.putpixel((px, py), c + (255,))
    return img


def sand():
    rng = random.Random(301)
    pal = [(214, 198, 148), (224, 210, 162), (232, 220, 174), (240, 230, 188)]
    img = Image.new("RGBA", (N, N))
    for y in range(N):
        for x in range(N):
            # Subtle horizontal wind ripples + crisp fine grain
            wave = (y % 4 == 0 and (x + y) % 3 != 0)
            c = pal[3] if wave and rng.random() < 0.55 else rng.choice(pal[:3])
            img.putpixel((x, y), c + (255,))
    return img


def gravel():
    rng = random.Random(302)
    pal = [(96, 92, 92), (118, 114, 112), (138, 134, 130), (158, 152, 146), (174, 168, 160)]
    img = Image.new("RGBA", (N, N))
    for y in range(N):
        for x in range(N):
            img.putpixel((x, y), rng.choice(pal) + (255,))
    return img


def glass():
    img = Image.new("RGBA", (N, N), (200, 230, 246, 20))
    frame = (182, 218, 236, 230)
    inner = (224, 246, 255, 190)
    for i in range(N):
        for p in [(i, 0), (i, 15), (0, i), (15, i)]:
            img.putpixel(p, frame)
    for p in [(2, 3), (3, 2), (4, 2), (2, 4), (11, 13), (12, 12), (13, 11)]:
        img.putpixel(p, inner)
    return img


def water_still():
    img = Image.new("RGBA", (N, N))
    pal = [(42, 108, 210), (54, 124, 224), (72, 146, 238), (98, 174, 248)]
    for y in range(N):
        for x in range(N):
            idx = (x // 2 + y // 2 + (1 if (x + y * 2) % 5 == 0 else 0)) % 4
            img.putpixel((x, y), pal[idx] + (186,))
    return img


def lava_still():
    img = Image.new("RGBA", (N, N))
    pal = [(178, 42, 14), (218, 76, 18), (246, 130, 26), (255, 198, 60), (255, 242, 146)]
    rng = random.Random(305)
    for y in range(N):
        for x in range(N):
            vein = ((x + y) % 6 == 0) or ((x * 2 - y) % 7 == 0)
            c = pal[4] if vein and rng.random() < 0.6 else pal[rng.randint(0, 3)]
            img.putpixel((x, y), c + (255,))
    return img


def main():
    os.makedirs(OUT, exist_ok=True)
    stone_img = from_grid(STONE_GRID, STONE_PAL)
    deepslate_img = from_grid(DEEPSLATE_GRID, DEEPSLATE_PAL)

    mossy_bricks = from_grid(BRICKS_GRID, STONE_BRICK_PAL)
    rng = random.Random(77)
    for y in range(N):
        for x in range(N):
            if BRICKS_GRID[y][x] in ("0", "1") and rng.random() < 0.48:
                mossy_bricks.putpixel((x, y), rng.choice([(74, 122, 50, 255), (96, 146, 62, 255)]))

    cracked_bricks = from_grid(BRICKS_GRID, STONE_BRICK_PAL)
    for p in [(3, 2), (4, 3), (5, 3), (6, 4), (11, 10), (12, 11), (12, 12), (13, 13)]:
        cracked_bricks.putpixel(p, (54, 56, 60, 255))

    cracked_deep = from_grid(BRICKS_GRID, DEEPSLATE_BRICK_PAL)
    for p in [(3, 2), (4, 3), (5, 3), (6, 4), (11, 10), (12, 11), (12, 12), (13, 13)]:
        cracked_deep.putpixel(p, (24, 25, 30, 255))

    textures = {
        "stone": stone_img,
        "deepslate": deepslate_img,
        "deepslate_top": deepslate_img,
        "cobblestone": from_grid(COBBLE_GRID, COBBLE_PAL),
        "dirt": from_grid(DIRT_GRID, DIRT_PAL),
        "grass_block_top": from_grid(GRASS_TOP_GRID, GRASS_TOP_PAL),
        "grass_block_side": grass_block_side(),
        "grass_block_snow": grass_block_snow(),
        "oak_planks": from_grid(PLANKS_GRID, OAK_PLANK_PAL),
        "spruce_planks": from_grid(PLANKS_GRID, SPRUCE_PLANK_PAL),
        "birch_planks": from_grid(PLANKS_GRID, BIRCH_PLANK_PAL),
        "oak_log": from_grid(BARK_GRID, OAK_BARK_PAL),
        "oak_log_top": log_top(OAK_BARK_PAL, OAK_PLANK_PAL),
        "spruce_log": from_grid(BARK_GRID, SPRUCE_BARK_PAL),
        "spruce_log_top": log_top(SPRUCE_BARK_PAL, SPRUCE_PLANK_PAL),
        "birch_log": from_grid(BIRCH_BARK_GRID, BIRCH_BARK_PAL),
        "birch_log_top": log_top({"0": (140, 142, 146), "1": (200, 202, 202), "2": (232, 232, 230)}, BIRCH_PLANK_PAL),
        "oak_leaves": from_grid(LEAVES_GRID, LEAVES_PAL),
        "spruce_leaves": from_grid(LEAVES_GRID, LEAVES_PAL),
        "birch_leaves": from_grid(LEAVES_GRID, LEAVES_PAL),
        "stone_bricks": from_grid(BRICKS_GRID, STONE_BRICK_PAL),
        "mossy_stone_bricks": mossy_bricks,
        "cracked_stone_bricks": cracked_bricks,
        "deepslate_bricks": from_grid(BRICKS_GRID, DEEPSLATE_BRICK_PAL),
        "cracked_deepslate_bricks": cracked_deep,
        "sand": sand(),
        "gravel": gravel(),
        "glass": glass(),
        "water_still": water_still(),
        "lava_still": lava_still(),
    }

    for kind in ORE_MASKS:
        textures[f"{kind}_ore"] = make_ore(stone_img, kind)
        textures[f"deepslate_{kind}_ore"] = make_ore(deepslate_img, kind)

    for name, img in textures.items():
        img.save(os.path.join(OUT, f"{name}.png"))
    print(f"Generated {len(textures)} crisp handcrafted 16x16 pixel-art textures in {os.path.normpath(OUT)}")


if __name__ == "__main__":
    main()
