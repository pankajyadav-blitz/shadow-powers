# Rise of Fighters

A 3D fighting game in round arenas, with human fighters in natural full colour. Play the story, fight the computer, or play with your friends on Wi-Fi: 1 against 1 or 2 against 2, up to four players.

26 fighters, each with an own power, super, thrown weapon, protection, voice and finishing move. 28 weapons, each with an own skill. 12 arenas. A story of 28 fights. Only the keyboard is needed; your fighter always aims at the opponent.

## Download

Take the file for your system from the [latest release](../../releases/latest):

| System | File | First start |
|---|---|---|
| Windows | `RiseOfFighters-windows.exe` | See "Windows blocks the game" below if it does not open. |
| Linux (64-bit Intel or AMD) | `RiseOfFighters-linux` | `chmod +x RiseOfFighters-linux`, then run it. |
| Mac | `RiseOfFighters-mac.zip` | Open it once. If the Mac refuses, go to System Settings, Privacy & Security, and choose Open Anyway. |

### Install with one command

Windows: open PowerShell and paste this. It puts the game on your desktop and in the Start menu, and starts it. Run it again to get a newer version.

```powershell
irm https://raw.githubusercontent.com/pankajyadav-blitz/rise-of-fighters/main/install.ps1 | iex
```

Ubuntu or Debian: paste this in a terminal.

```sh
curl -fsSL https://raw.githubusercontent.com/pankajyadav-blitz/rise-of-fighters/main/install.sh | sh
```

### Windows blocks the game

The download is not signed by a publisher Windows knows, so Windows cannot tell who made it. That warning is right: only go on if you took the file from this page.

- "Windows protected your PC": choose More info, then Run anyway.
- "Smart App Control blocked an app": Windows allows no exception for a single app. Please do not switch this protection off just for a game. Play on another computer, or wait for a signed version.
- On a work computer, ask your IT team first.

We want to have the Windows file signed by SignPath Foundation, a free service for open-source programs, see [CODE_SIGNING.md](CODE_SIGNING.md). Until a release says that it is signed, these messages are normal.

### Remove the game

- Windows: delete `RiseOfFighters.exe` from your desktop, "Rise of Fighters" from the Start menu, and the folder `%APPDATA%\RiseOfFighters` with your progress.
- Linux: `rm -r ~/.local/bin/rise-of-fighters ~/.local/share/applications/rise-of-fighters.desktop ~/.local/share/icons/hicolor/256x256/apps/rise-of-fighters.png ~/.local/share/RiseOfFighters`, and delete the icon on your desktop.
- Mac: delete the app and the folder `~/.local/share/RiseOfFighters`.

### Linux needs

A 2022 or newer system (Ubuntu 22.04, Debian 12 or later). On Ubuntu or Debian also: `sudo apt install libasound2t64 libwayland-client0 libxkbcommon-x11-0 mesa-vulkan-drivers` (write `libasound2` on Ubuntu 22.04 and Debian 12).

Everything else is inside the one file. The game needs a graphics card or built-in graphics with Vulkan, DirectX 12 or Metal.

## Keys

| Key | Move |
|---|---|
| W, S | Closer to the opponent, away |
| A, D | Circle around the opponent |
| Space | Jump |
| C | Duck: high hits and thrown weapons pass over you |
| O | Dodge in the direction you hold |
| Q | Block hits from the front; just before the hit it is a parry |
| J | Weapon attack; press again for a combo, hold W for a heavy attack |
| K | Kick; hold W for a front kick |
| L | Grab and throw, also through a block; press L quickly to escape a grab |
| U | Throw your fighter's own weapon: ninja stars, harpoon, chakram and others |
| E | Power; super when the energy bar is full |
| I | Protection against hits and powers |
| Tab | Aim at the other opponent (2 against 2) |
| Esc | Pause or leave |
| F7 | Music and sounds of the arena: full, medium, quiet, off |
| F8 | All sounds: full, medium, quiet, off |
| F10 | Picture quality: high, medium, low or automatic. Automatic starts on high and steps down when the computer is too slow |
| F11 | Full screen or window; the game remembers your choice |

Keys work together, for example D and Q to circle while you block.

## How to win

- Head hits hurt most. Leg hits hurt less, but the opponent limps for a moment.
- A parry or a dodge at the last moment makes your next hit stronger.
- Block covers only the front. Walk around a blocking opponent, or throw them with L.
- Keep 25 energy for your protection when the opponent's bar is full.
- Every protection is different: some burn, freeze or poison the attacker, some throw powers back, Mukage's smoke hides him, Trisya heals her friend too.

## Who is who

Before a fight everybody is shown with name, fighter, weapon and side. In the fight every fighter has a name over the head; on Wi-Fi it is the name you typed, up to six letters, with the fighter next to it. The colours tell the sides apart:

- **You**: blue outline, a blue ring on the floor with an arrow that points at your target.
- **Team mate**: green.
- **Opponents**: red. The one you aim at carries a yellow arrow and the word Target. Tab changes the target.

## Weapons and their skills

Any fighter can carry any weapon. Choose the one that fits your plan.

| Weapon | Skill | What it does |
|---|---|---|
| Fists | Rising rhythm | every hit of a combo is stronger than the one before |
| Sword | Counter | a hit after a parry or a perfect dodge does nearly double damage |
| Daggers | Backstab | 60 % more damage from behind |
| Staff | Long push | throws the opponent far away |
| War hammer | Guard breaker | hurts right through a block |
| Nunchaku | Daze | the opponent stays stunned for longer |
| Spear | Keen tip | 30 % more damage from the far end of its reach |
| Twin axes | Finisher | 40 % more damage to an opponent who is nearly beaten |
| Sai | Blade catcher | whoever hits your block loses their balance |
| Scythe | Reaper | gives you back health with every hit |
| Mace | Shield crusher | hits through stone skin, iron skin and other protections |
| Trident | Storm caller | fills your power nearly twice as fast |
| Twin sabres | Dancer | you can dodge again almost at once |
| Greatsword | Unstoppable | punches and kicks do not interrupt its heavy blows |
| Glaive | Hamstring | slows the opponent's steps |
| Claws | Open wounds | the opponent goes on bleeding after a hit |
| Katana | First cut | the first hit of every attack does 30 % more damage |
| Tonfas | Wall | blocking costs almost no health and fills your power |
| War fans | Feather step | quick dodges, and a block that costs little health |
| Gada | Ringing blow | the opponent's head rings: they stay stunned for longer |
| Rapier | Duellist | more damage from the tip and right after a parry or a perfect dodge |
| Chain | Short leash | hits hardly push the opponent away and slow them down |
| Sickles | Harvest | cuts bleed, and a weak opponent takes more damage |
| Halberd | Gate crusher | a third of every blow goes through a block, from far away |
| Scimitar | Sand dance | every hit of a combo is stronger than the one before |
| Whip | Whip crack | the last part of its long reach hurts most |
| Crescent blade | Moonlight | fills your power faster and gives back a little health |
| Gauntlets | Stone breaker | breaks through protections and through a block |

Reach has a price:

- **Long** (staff, spear, trident, glaive, scythe, greatsword, halberd, chain, whip, rapier): they keep opponents away, but small pokes hardly stop anybody, blows up close are weaker, and a miss leaves you open for longer.
- **Light** (daggers, nunchaku, sai, claws, tonfas, war fans, gauntlets): your feet are quicker, so you can get inside the reach of a long weapon.
- **Heavy** (hammer, mace): strong blows, slower feet.

Against a long weapon: block the first blow or dodge it, then walk in and attack. In 2 against 2 stay out of the way of blows meant for your friend: whoever stands in the path of a weapon, a tool or a power is hurt too. Friends never hurt each other.

## Ten fighters with unusual powers

| Fighter | Power and super | Throws | Protection |
|---|---|---|---|
| Hanemi, fan dancer | Blossom ring, Petal storm | Hairpins | Petal veil: fast steps, washes off poison and fire |
| Damaru, war drummer | War drum (three beats), Thunder drums | Bronze disc | War cry: he and his friend stand like rocks |
| Dhumek, star watcher | Falling star, Meteor shower | Star shards | Star ward: sends powers back and fills his energy |
| Lohgar, jailer | Shackle, Iron cage | Manacles that hold | Iron cell: takes most of a hit and stops the attacker |
| Korvya, crow thief | Crow flock, Crow storm | Feathers | Feather cloak: gone for a moment |
| Gajrok, giant | Stampede, Earthquake | Javelin | Thick hide: nothing knocks him back |
| Jinzar, lamp spirit | Flame wave, Wishing fire | Oil lamp | Smoke form: burns whoever hits him |
| Sarpya, serpent queen | Venom spit, Snake pit | Fang darts | Scale skin: poisons whoever hits her |
| Selvya, moon hunter | Moon arc (hits going and coming), Moon fall | Moon blade | Moon veil: powers turn into energy and a little health |
| Tsedor, mountain monk | Spirit palm, Thousand palms | Prayer beads | Inner peace: gives back health and washes everything off |

Step aside when a ring appears under you: that is where Dhumek's star will fall. A dodge shakes off Fuzek's time bomb. Keep out of Rosvyn's reach and the drain stops.

## Play with friends on the same Wi-Fi

1. All computers join the same Wi-Fi and use the same version of the game.
2. One player chooses Play with friends, then Create a game, and picks 1 against 1 or 2 against 2.
3. The others choose Join a game and pick it from the list. If the list stays empty, choose Type the address myself and enter the address shown in the lobby.
4. In the lobby everybody can go to the other team. Computers take the free places in 2 against 2. Everybody else presses Ready, then the one who created the game picks Start the fight.
5. If Windows or macOS asks about the network, allow the game. Nothing has to be changed in the firewall: both games write to each other first, and firewalls let the answers through.

Office and guest Wi-Fis often keep computers apart, and no game can change that. In that case use a phone hotspot for everybody.

**Team word:** everybody can type the same Team word, 6 letters or more, before creating or joining a game. Then only friends who know it can join, and nobody in between can read or change anything. The game remembers it. Use one when you do not trust the Wi-Fi, and choose a word that strangers would not guess. It also helps in large networks where the list stays empty.

## Play with a friend on another Wi-Fi

The games find each other here too, without addresses or codes.

1. Everybody opens Play with friends and types the same Team word.
2. One creates a game. The others pick Join a game and see it in the list, marked "another Wi-Fi".

This works when both Wi-Fis have IPv6, which many providers give. The game says so when it cannot work. Some company networks block such connections; then use a phone hotspot for everybody.

To find each other, the games leave short notes on the free public service ntfy.sh. The notes are encrypted with your team word. Without a team word nothing is sent there. The fight itself goes directly between your computers and is always encrypted.

How it works, and what it protects against, is in [docs/PROTOCOL.md](docs/PROTOCOL.md). The game uses UDP port 27800, and 27801 to 27803 for further copies on one computer.

## Build it yourself

`cargo build --release -p shadow_powers` with a current Rust. On Linux install `libasound2-dev` first.

## Code signing policy

See [CODE_SIGNING.md](CODE_SIGNING.md).

## Privacy

No accounts, no tracking. [PRIVACY.md](PRIVACY.md) says what the game stores and sends.

## Credits

- Movement: the data used in this project was obtained from mocap.cs.cmu.edu. The database was created with funding from NSF EIA-0196217. Converted to BVH by Bruce Hahne.
- Bodies: made with MPFB and MakeHuman (CC0).
- Voices: HaelDB, qubodup, thebardofblasphemy, Cici Fyre, Nocturnal_Vanguard, SkyRae and pushkin. Announcer: Kenney (Voiceover Pack: Fighter). Blows and blades: Independent.nu and StarNinjas.
- Surfaces: ambientCG and Poly Haven.
- Fonts: Rozha One by Indian Type Foundry and Barlow Condensed by The Barlow Project Authors (SIL Open Font License).
- Engine: Bevy, with many other free Rust libraries.

All licence texts are in [THIRD-PARTY-LICENSES.txt](THIRD-PARTY-LICENSES.txt). The game saves them next to your progress when you open Credits. After a change of the libraries, run `python3 packaging/third_party_licenses.py`.
