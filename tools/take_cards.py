"""Takes the finished card pictures into the game, cut and shrunk to the size the menus show. Started by take_cards.sh."""
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageEnhance

made, painted, target = map(Path, sys.argv[1:4])
PORTRAIT_CANVAS_HEIGHT = 760
SOLID = 60


def opened(name):
    return Image.open(made / f"{name}.webp").convert("RGBA")


def save(picture, folder, name, quality=86):
    (target / folder).mkdir(parents=True, exist_ok=True)
    picture.save(target / folder / f"{name}.webp", "WEBP", quality=quality, alpha_quality=92, method=6)


def without_empty_top(picture):
    return picture.crop((0, picture.getbbox()[1], picture.width, picture.height))


def with_the_body_in_the_middle(picture):
    weight = np.asarray(picture)[..., 3].sum(axis=0, dtype=float)
    filled = np.nonzero(weight)[0]
    middle = int((weight * np.arange(len(weight))).sum() / weight.sum())
    reach = max(middle - filled[0], filled[-1] - middle) + 4
    return picture.crop((middle - reach, 0, middle + reach, round(picture.height * 0.982)))


def laid_flat(picture):
    """A long weapon is turned, so that it fills its case."""
    y, x = np.nonzero(np.asarray(picture)[..., 3] > SOLID)
    spread, ways = np.linalg.eigh(np.cov(np.stack([x, y])))
    if spread[1] > spread[0] * 7:
        across, down = ways[:, 1] * np.sign(ways[0, 1])
        picture = picture.rotate(np.degrees(np.arctan2(down, across)) + 5, Image.BICUBIC, expand=True)
    return picture.crop(picture.getbbox())


def with_strong_colours(picture):
    return ImageEnhance.Contrast(ImageEnhance.Color(picture).enhance(1.4)).enhance(1.14)


def shrunk(picture, width, height):
    picture.thumbnail((width, height), Image.LANCZOS)
    return picture


for file in sorted(made.glob("portraits_*.webp")):
    model, picture = file.stem.removeprefix("portraits_"), opened(file.stem)
    share = PORTRAIT_CANVAS_HEIGHT / picture.height
    portrait = without_empty_top(picture.resize((round(picture.width * share), PORTRAIT_CANVAS_HEIGHT), Image.LANCZOS))
    save(portrait, "portraits", model)
    save(shrunk(portrait.crop((0, 0, portrait.width, min(portrait.height, round(portrait.width * 1.3)))), 240, 312), "faces", model)
for file in sorted(made.glob("fighters_*.webp")):
    save(with_the_body_in_the_middle(opened(file.stem)), "fighters", file.stem.removeprefix("fighters_"))
for file in sorted(made.glob("kneels_*.webp")):
    picture = opened(file.stem)
    save(shrunk(picture.crop(picture.getbbox()), 900, 560), "kneels", file.stem.removeprefix("kneels_"))
for file in sorted(made.glob("weapons_*.webp")):
    picture = opened(file.stem)
    save(shrunk(picture.crop(picture.getbbox()), 200, 200), "weapons", file.stem.removeprefix("weapons_"))
    save(shrunk(laid_flat(picture), 720, 420), "weapons_lying", file.stem.removeprefix("weapons_"))
for file in sorted(made.glob("arenas_*.webp")):
    name, picture = file.stem.removeprefix("arenas_"), with_strong_colours(Image.open(file).convert("RGB"))
    save(picture, "arenas", name, 84)
    save(shrunk(picture.copy(), 800, 500), "arenas_small", name, 80)
for file in sorted(painted.glob("*.webp")):
    kind, _, model = file.stem.partition("_")
    folder = {"power": "powers", "crest": "crests"}.get(kind, "paint")
    (target / folder).mkdir(parents=True, exist_ok=True)
    (target / folder / f"{model if folder != 'paint' else file.stem}.webp").write_bytes(file.read_bytes())
whole = sum(file.stat().st_size for file in target.rglob("*.webp"))
print(f"{len(list(target.rglob('*.webp')))} pictures, {whole / 1e6:.1f} MB")
