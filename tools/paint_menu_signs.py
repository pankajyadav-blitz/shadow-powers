"""Paints the small signs of the menus that are not photographs: paint_menu_signs.py <folder assets/cards/paint> <RozhaOne-Regular.ttf>

Lantern (dark, and its light), padlock, and the words of the result page in brass.
"""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageChops, ImageDraw, ImageFilter, ImageFont

target, font_file = Path(sys.argv[1]), sys.argv[2]
FINE = 4


def save(picture, name):
    picture.save(target / f"{name}.webp", "WEBP", quality=90, alpha_quality=95, method=6)


def curve(points, steps=24):
    """A quadratic bend through start, control and end."""
    (ax, ay), (bx, by), (cx, cy) = points
    return [((1 - t) ** 2 * ax + 2 * t * (1 - t) * bx + t * t * cx, (1 - t) ** 2 * ay + 2 * t * (1 - t) * by + t * t * cy) for t in np.linspace(0, 1, steps)]


def sheet(width, height, left, top, scale):
    picture = Image.new("RGBA", (round(width * scale * FINE), round(height * scale * FINE)))
    pen = ImageDraw.Draw(picture)
    at = lambda points: [((x - left) * scale * FINE, (y - top) * scale * FINE) for x, y in points]
    return picture, pen, at, scale * FINE


def smaller(picture):
    return picture.resize((picture.width // FINE, picture.height // FINE), Image.LANCZOS)


picture, pen, at, unit = sheet(74, 92, -20, 0, 2)
pen.line(at([(17, 0), (17, 16)]), "#9a7238", round(2 * unit))
pen.polygon(at(curve([(5, 24), (17, 10), (29, 24)])), "#c8954a")
pen.polygon(at([(3, 28), (31, 28)] + curve([(34, 64), (17, 72), (0, 64)])), "#231514")
brass = round(2.6 * unit)
frame = [[(3, 28), (31, 28)], curve([(0, 64), (17, 72), (34, 64)]), [(11, 28), (9, 67)], [(23, 28), (25, 67)]]
for line in frame:
    pen.line(at(line), "#c8954a", brass, "curve")
pen.line(at([(17, 69), (17, 85)]), "#a9301d", round(3.5 * unit))
save(smaller(picture), "lantern_dark")

picture, pen, at, unit = sheet(128, 128, 17 - 64, 46 - 64, 2)
y, x = np.mgrid[0 : picture.height, 0 : picture.width] / unit
away = np.clip(np.hypot(x - 64, y - 68) / 62, 0, 1)[..., None]
halo = np.array([255, 207, 117, 153]) * (1 - away) + np.array([255, 176, 74, 0]) * away
picture = Image.fromarray(halo.round().astype(np.uint8), "RGBA")
flame = Image.new("L", picture.size)
ImageDraw.Draw(flame).polygon(at([(5, 29), (29, 29)] + curve([(32, 63), (17, 69), (2, 63)])), 255)
down = np.clip((y - (29 + 18)) / 37, 0, 1)
stops = np.array([[255, 210, 122], [255, 243, 204], [255, 157, 60]], float)
colors = np.stack([np.interp(down, [0, 0.55, 1], stops[:, part]) for part in range(3)], -1)
picture.paste(Image.fromarray(colors.round().astype(np.uint8), "RGB"), (0, 0), flame)
bars = ImageDraw.Draw(picture)
for line in frame:
    bars.line(at(line), "#c8954a", brass, "curve")
save(smaller(picture), "lantern_lit")

picture, pen, at, unit = sheet(34, 42, 0, 0, 3)
ring = at([(8, 3), (26, 21)])
pen.arc([*ring[0], *ring[1]], 180, 360, "#e0b265", round(4 * unit))
for side in (8, 22):
    pen.rectangle([*at([(side, 11.5)])[0], *at([(side + 4, 20)])[0]], "#e0b265")
pen.rounded_rectangle([*at([(2, 18)])[0], *at([(32, 41)])[0]], 2 * unit, "#b98a42")
pen.rectangle([*at([(2, 18)])[0], *at([(32, 22)])[0]], "#f3d596")
pen.ellipse([*at([(14, 26)])[0], *at([(20, 32)])[0]], "#241304")
pen.rectangle([*at([(15.4, 30)])[0], *at([(18.6, 36.5)])[0]], "#241304")
save(smaller(picture), "padlock")

tile = Image.open(target / "brass.webp").convert("RGB")


def words_in_metal(words, name, is_won):
    font = ImageFont.truetype(font_file, 200)
    left, top, right, bottom = font.getbbox(words)
    edge = 16
    shape = Image.new("L", (right - left + edge * 2, bottom - top + edge * 2))
    ImageDraw.Draw(shape).text((edge - left, edge - top), words, 255, font)
    down = np.linspace(0, 1, shape.height)[:, None, None]
    if is_won:
        metal = Image.new("RGB", shape.size)
        for x in range(0, shape.width, tile.width):
            for y in range(0, shape.height, tile.height):
                metal.paste(tile, (x, y))
        color = np.asarray(metal, float)
        bright, dark = np.clip(1 - down / 0.45, 0, 1) * 0.67, np.clip((down - 0.45) / 0.55, 0, 1) * 0.53
        color = color * (1 - bright) + np.array([255, 244, 214]) * bright
        color = color * (1 - dark) + np.array([74, 38, 8]) * dark
    else:
        color = np.array([233, 220, 200]) * (1 - down) + np.array([143, 125, 108]) * down
        color = np.broadcast_to(color, (shape.height, shape.width, 3))
    # Light from above on the edge of every letter.
    edge_light = np.asarray(ImageChops.subtract(shape, ImageChops.offset(shape, 0, 4)), float)[..., None] / 255
    color = color * (1 - edge_light * 0.55) + np.array([255, 246, 220]) * edge_light * 0.55
    letters = Image.fromarray(np.clip(color, 0, 255).astype(np.uint8), "RGB").convert("RGBA")
    letters.putalpha(shape)
    picture = Image.new("RGBA", shape.size)
    depth = Image.new("RGBA", shape.size, "#2a1406")
    depth.putalpha(ImageChops.lighter(ImageChops.offset(shape, 0, 4), ImageChops.offset(shape, 0, 8)).filter(ImageFilter.GaussianBlur(0.8)))
    picture.alpha_composite(depth)
    picture.alpha_composite(letters)
    save(picture, name)


for words, name in (("You win", "you_win"), ("You lose", "you_lose"), ("Your team wins", "your_team_wins"), ("Your team loses", "your_team_loses")):
    words_in_metal(words, name, "win" in name)
