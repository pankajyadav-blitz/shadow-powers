"""Writes THIRD-PARTY-LICENSES.txt: everything in the game that others made, with the texts that must travel with it.

Usage: python3 packaging/third_party_licenses.py
Needs cargo, the rust-docs part of Rust and the internet. Run it again after every change of Cargo.lock.
"""
import html
import json
import re
import subprocess
import sys
import urllib.request
from pathlib import Path

REPOSITORY = Path(__file__).resolve().parent.parent
OUTPUT = REPOSITORY / "THIRD-PARTY-LICENSES.txt"
SYSTEMS = ["x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu", "aarch64-apple-darwin", "x86_64-apple-darwin"]
LICENSES_THAT_LEAVE_OUR_CODE_FREE = {
    "0BSD", "Apache-2.0", "Apache-2.0 WITH LLVM-exception", "BSD-2-Clause", "BSD-3-Clause", "CC0-1.0", "CDLA-Permissive-2.0",
    "ISC", "MIT", "MIT-0", "Unicode-3.0", "Unlicense", "Zlib",
}
LICENSE_FILE = re.compile(r"(licen[cs]e|copying|copyright|notice|unlicense)", re.IGNORECASE)
NOTICE_FILE = re.compile(r"(copyright|notice|.*chromium)", re.IGNORECASE)
STANDARD_LIBRARY_PARTS = {
    "addr2line", "adler2", "cfg-if", "compiler_builtins", "gimli", "hashbrown", "libc", "memchr", "miniz_oxide", "object",
    "rustc-demangle", "rustc-literal-escaper",
}
TEXTS_BEVY_LEAVES_OUT = [
    ("Temporal reprojection in Bevy", "playdeadgames/temporal", "master", "LICENSE.txt"),
]
RULE = "=" * 100
GAME_MATERIAL = """\
Movement recordings
    The data used in this project was obtained from mocap.cs.cmu.edu. The database was created with funding from
    NSF EIA-0196217. Carnegie Mellon University allows its use in research and commercial projects worldwide.
    The files were converted to the BVH format by Bruce Hahne (cgspeed.com), who adds no restrictions.

Bodies of the fighters
    Made with MPFB, which is part of the MakeHuman project (makehumancommunity.org). Its base mesh, shapes and
    skeletons are released under CC0 1.0 Universal (creativecommons.org/publicdomain/zero/1.0) by
    Data Collection AB, Joel Palmius and Jonas Hauquier. Clothes, armour and hair are made for this game.

Voices of the fighters
    Every voice is cut, tuned and mixed for this game from these recordings:
    Male Grunt/Yelling sounds by HaelDB, OGA-BY 3.0 or CC0 1.0 (used here under CC0),
        opengameart.org/content/male-gruntyelling-sounds
    15 vocal male strain/hurt/pain/jump sounds by qubodup, CC0 1.0,
        opengameart.org/content/15-vocal-male-strainhurtpainjump-sounds
    grunts of male death and pain by thebardofblasphemy, CC0 1.0, opengameart.org/content/grunts-male-death-and-pain
    Female RPG Voice Starter Pack by cicifyre (Cici Fyre, cicifyre.itch.io), CC0 1.0,
        opengameart.org/content/female-rpg-voice-starter-pack
    Female Hurt Grunts & Groans, Female Scream 1 and Evil Screech 1 by Nocturnal_Vanguard (AuraVoice), CC0 1.0,
        opengameart.org/content/female-hurt-grunts-groans, opengameart.org/content/female-scream-1 and
        opengameart.org/content/evil-screech-1
    Female Warrior Cheer by SkyRae, offered under several licences and used here under CC0 1.0,
        opengameart.org/content/female-warrior-cheer
    Female Warrior Grunts by SkyRae, Creative Commons Attribution 3.0 (creativecommons.org/licenses/by/3.0), changed
        in pitch, length and tone for this game, opengameart.org/content/female-warrior-grunts
    pandoramachineannalisaloefflerscreams_03 by pushkin, CC0 1.0, freesound.org/people/pushkin/sounds/241591,
        from the collection Female screams by congusbongus, opengameart.org/content/female-screams

Voice of the announcer
    Voiceover Pack: Fighter by Kenney Vleugels (Kenney.nl), CC0 1.0,
    opengameart.org/content/voiceover-pack-fighter-40-taunts

Recorded blows and blades
    37 hits/punches by Independent.nu, submitted by qubodup, CC0 1.0, opengameart.org/content/37-hitspunches
    20 Sword Sound Effects (Attacks and Clashes) by StarNinjas, CC0 1.0,
    opengameart.org/content/20-sword-sound-effects-attacks-and-clashes

Surfaces
    ambientCG (ambientcg.com) and Poly Haven (polyhaven.com), released under CC0 1.0 Universal.

Fonts
    Rozha One, Copyright (c) 2014 Indian Type Foundry (info@indiantypefoundry.com), SIL Open Font License 1.1 (text
    below). Rozha is a trademark of the Indian Type Foundry.
    Barlow Condensed, Copyright 2017 The Barlow Project Authors, SIL Open Font License 1.1 (text below).
"""


def run(*command):
    return subprocess.run(command, cwd=REPOSITORY, check=True, capture_output=True, text=True).stdout


def download(address):
    with urllib.request.urlopen(address, timeout=60) as answer:
        return answer.read().decode()


def crates_in_the_game():
    names_and_versions = set()
    for system in SYSTEMS:
        tree = run("cargo", "tree", "--locked", "-p", "shadow_powers", "-e", "normal,no-proc-macro", "--target", system, "--prefix", "none", "-f", "{p}")
        names_and_versions |= {tuple(line.split()[:2]) for line in tree.splitlines()}
    packages = json.loads(run("cargo", "metadata", "--locked", "--format-version", "1"))["packages"]
    crates = [package for package in packages if package["source"] and (package["name"], f"v{package['version']}") in names_and_versions]
    return sorted(crates, key=lambda crate: (crate["name"], crate["version"]))


def has_a_fitting_license(expression):
    alternatives = re.split(r" OR |/", expression.replace("(", "").replace(")", ""))
    needed_together = [part for alternative in alternatives for part in alternative.split(" AND ")] if " AND " in expression else []
    if needed_together:
        return all(part.strip() in LICENSES_THAT_LEAVE_OUR_CODE_FREE for part in needed_together)
    return any(alternative.strip() in LICENSES_THAT_LEAVE_OUR_CODE_FREE for alternative in alternatives)


def license_files_online(crate, folder, known={}):
    revision = json.loads((folder / ".cargo_vcs_info.json").read_text())["git"]["sha1"]
    project = re.search(r"github\.com/([^/]+/[^/]+?)(\.git)?/?$", crate["repository"]).group(1)
    if (project, revision) not in known:
        names = [entry["name"] for entry in json.loads(download(f"https://api.github.com/repos/{project}/contents/?ref={revision}"))]
        known[project, revision] = {
            name: download(f"https://raw.githubusercontent.com/{project}/{revision}/{name}") for name in names if LICENSE_FILE.match(name)
        }
    return known[project, revision]


def texts_to_keep(expression, files):
    """One licence is enough where the authors offer a choice; MIT names the authors."""
    mit_files = [name for name in files if re.search(r"mit", name, re.IGNORECASE)]
    if " AND " in expression or not mit_files:
        return files.values()
    return [text for name, text in files.items() if name in mit_files or NOTICE_FILE.match(name)]


def license_texts(crate):
    folder = Path(crate["manifest_path"]).parent
    files = {path.name: path.read_text(errors="replace") for path in sorted(folder.iterdir()) if path.is_file() and LICENSE_FILE.match(path.name)}
    files = files or license_files_online(crate, folder)
    if not files:
        name = "Apache-2.0" if "Apache-2.0" in crate["license"] else crate["license"]
        text = (rust_documents() / f"licenses/{name}.txt").read_text()
        files = {name: re.sub(r"Copyright \(c\) <year> <[^>]*>", f"Copyright (c) {', '.join(crate['authors'])}", text)}
        print(f"{crate['name']} {crate['version']} comes without a licence text, so the standard text of {name} is used")
    return texts_to_keep(crate["license"], files)


def notices_inside(crate):
    """Bevy holds code of others whose notices stand only in the source files."""
    for path in sorted((Path(crate["manifest_path"]).parent / "src").rglob("*")):
        if path.suffix not in (".rs", ".wesl", ".wgsl"):
            continue
        for block in re.findall(r"/\*.*?\*/|(?:^[ \t]*//[^\n]*\n)+", path.read_text(errors="replace"), re.DOTALL | re.MULTILINE):
            words = "\n".join(re.sub(r"^\s*(//[/!]?|/?\*+/?)\s?(> ?)?", "", line).rstrip() for line in block.splitlines())
            if re.search(r"copyright (\(c\)|©|\d{4})", words, re.IGNORECASE):
                yield path.name, words


def rust_documents():
    return Path(run("rustc", "--print", "sysroot").strip()) / "share/doc/rust"


def standard_library_texts():
    page = (rust_documents() / "COPYRIGHT-library.html").read_text()
    for part in page.split("<h3>")[1:]:
        name = re.match(r"\W*([\w-]+?)-\d", html.unescape(part))
        if not name or name.group(1) not in STANDARD_LIBRARY_PARTS:
            continue
        files = {file: html.unescape(text) for file, text in re.findall(r"<code>([^<]+)</code></summary>\s*<pre>(.*?)</pre>", part, re.DOTALL)}
        for text in texts_to_keep("", files):
            yield f"Rust standard library ({name.group(1)})", text


def main():
    crates = crates_in_the_game()
    unfitting = [f"{crate['name']} {crate['version']}: {crate['license']}" for crate in crates if not has_a_fitting_license(crate["license"] or "")]
    if unfitting:
        sys.exit("These licences need a closer look first:\n" + "\n".join(unfitting))

    owners_of = {}

    def keep(owner, text):
        lines = [line.rstrip() for line in text.strip("\n").expandtabs(4).splitlines()]
        owners, _ = owners_of.setdefault(" ".join(text.split()), ([], "\n".join(lines)))
        if owner not in owners:
            owners.append(owner)

    for font, file in [("Barlow Condensed (font)", "OFL.txt"), ("Rozha One (font)", "OFL-RozhaOne.txt")]:
        keep(font, (REPOSITORY / "crates/shadow_powers/assets/fonts" / file).read_text())
    for crate in crates:
        for text in license_texts(crate):
            keep(f"{crate['name']} {crate['version']}", text)
        if crate["name"].startswith("bevy"):
            for file, notice in notices_inside(crate):
                keep(f"{crate['name']} {crate['version']} ({file})", notice)
    for owner, project, revision, file in TEXTS_BEVY_LEAVES_OUT:
        keep(owner, download(f"https://raw.githubusercontent.com/{project}/{revision}/{file}"))
    for owner, text in standard_library_texts():
        keep(owner, text)

    table = "\n".join(f"    {crate['name']} {crate['version']}: {crate['license']}" for crate in crates)
    texts = "\n\n".join(f"{RULE}\nUsed by: {', '.join(owners)}\n{RULE}\n\n{text}" for owners, text in owners_of.values())
    OUTPUT.write_text(
        "Rise of Fighters: work of others in this game\n\n"
        f"{GAME_MATERIAL}\n"
        "Program libraries\n"
        "    The game is written in Rust with the Bevy engine (bevy.org). It contains the Rust standard library\n"
        "    (MIT OR Apache-2.0) and these libraries:\n\n"
        f"{table}\n\n{texts}\n"
    )
    print(f"{OUTPUT.name}: {len(crates)} libraries, {len(owners_of)} different texts, {OUTPUT.stat().st_size // 1024} KB")


main()
