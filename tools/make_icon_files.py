"""Writes every icon file of the game, and the Windows resources (icon and version) that are built into the exe.
python make_icon_files.py <icon.png> <crates/shadow_powers/icon>"""
import re
import struct
import sys
from pathlib import Path

from PIL import Image

picture, folder = sys.argv[1], Path(sys.argv[2])
ICON, GROUP_OF_ICONS, VERSION = 3, 14, 16
ENGLISH = 0x409
UNICODE = 1200

icon = Image.open(picture).convert("RGBA")
icon.resize((256, 256), Image.LANCZOS).save(folder / "icon_256.png", optimize=True)
icon.save(folder / "icon.ico", sizes=[(side, side) for side in (16, 24, 32, 48, 64, 128, 256)])
icon.save(folder / "icon.icns")
(folder / "window_64.rgba").write_bytes(icon.resize((64, 64), Image.LANCZOS).tobytes())
icon.resize((640, 640), Image.LANCZOS).save(folder / "loading_640.webp", quality=88, method=6)


def padded(block):
    return block + bytes(-len(block) % 4)


def resource(kind, number, content, flags=0x1030):
    head = struct.pack("<HHHHIHHII", 0xFFFF, kind, 0xFFFF, number, 0, flags if kind != VERSION else 0x30, ENGLISH, 0, 0)
    return padded(struct.pack("<II", len(content), len(head) + 8) + head + content)


def text(words):
    return words.encode("utf-16-le") + b"\0\0"


def version_block(key, content=b"", content_length=0, is_text=True, inner=()):
    block = padded(bytes(6) + text(key))
    if content:
        block = block + content
    for part in inner:
        block = padded(block) + part
    return struct.pack("<HHH", len(block), content_length, int(is_text)) + block[6:]


wanted = (folder / "windows.rc").read_text()
values = re.findall(r'VALUE "(\w+)", "([^"]*)"', wanted)
large, middle, small, build = map(int, re.search(r"FILEVERSION (\d+),(\d+),(\d+),(\d+)", wanted).groups())
numbers = (large << 16 | middle, small << 16 | build)
fixed = struct.pack("<13I", 0xFEEF04BD, 0x10000, *numbers, *numbers, 0, 0, 0, 0, 0, 0, 0)
strings = version_block("040904b0", inner=[version_block(name, text(words), len(words) + 1) for name, words in values])
version = version_block("VS_VERSION_INFO", fixed, len(fixed), False, [
    version_block("StringFileInfo", inner=[strings]),
    version_block("VarFileInfo", inner=[version_block("Translation", struct.pack("<HH", ENGLISH, UNICODE), 4, False)]),
])

ico = (folder / "icon.ico").read_bytes()
count = struct.unpack_from("<H", ico, 4)[0]
resources, group = bytes.fromhex("0000000020000000ffff0000ffff00000000000000000000") + bytes(8), struct.pack("<HHH", 0, 1, count)
for number in range(1, count + 1):
    entry = ico[6 + 16 * (number - 1):6 + 16 * number]
    size, start = struct.unpack_from("<II", entry, 8)
    resources += resource(ICON, number, ico[start:start + size], 0x1010)
    group += entry[:12] + struct.pack("<H", number)
resources += resource(GROUP_OF_ICONS, 1, group) + resource(VERSION, 1, version)
(folder / "windows.res").write_bytes(resources)
