# Shadow Powers

A 3D shadow fighting game in round arenas. Play the story, fight the computer, or play with your friends on Wi-Fi: 1 against 1 or 2 against 2, up to four players.

16 fighters, each with an own power, super, thrown weapon and protection. 18 weapons, each with an own skill. 9 arenas. Only the keyboard is needed; your fighter always aims at the opponent.

## Download

Take the file for your system from the [latest release](../../releases/latest):

| System | File | First start |
|---|---|---|
| Windows | `ShadowPowers-windows.exe` | See "Windows blocks the game" below if it does not open. |
| Linux (64-bit Intel or AMD) | `ShadowPowers-linux` | `chmod +x ShadowPowers-linux`, then run it. |
| Mac | `ShadowPowers-mac.zip` | Right-click the app, choose Open. |

### Install with one command

Windows: open PowerShell and paste this. It puts the game on your desktop and in the Start menu, and starts it. Run it again to get a newer version.

```powershell
irm https://raw.githubusercontent.com/pankajyadav-blitz/shadow-powers/main/install.ps1 | iex
```

Ubuntu or Debian: paste this in a terminal.

```sh
curl -fsSL https://raw.githubusercontent.com/pankajyadav-blitz/shadow-powers/main/install.sh | sh
```

### Windows blocks the game

The game is not signed by a publisher Windows knows.

- "Windows protected your PC": choose More info, then Run anyway.
- "Smart App Control blocked an app": Windows has no exception for a single app. The game only runs with Smart App Control off (Windows Security, App & browser control). That lowers the protection of the whole computer, so decide for yourself, and ask your IT team on a work computer.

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
| F11 | Full screen or window; the game remembers your choice |

Keys work together, for example D and Q to circle while you block.

## How to win

- Head hits hurt most. Leg hits hurt less, but the opponent limps for a moment.
- A parry or a dodge at the last moment makes your next hit stronger.
- Block covers only the front. Walk around a blocking opponent, or throw them with L.
- Keep 25 energy for your protection when the opponent's bar is full.
- Every protection is different: some burn, freeze or poison the attacker, some throw powers back, Kenji's smoke hides him, Ishani heals her friend too.

## Who is who

Every fighter has a name over the head; on Wi-Fi it is the name you typed, up to six letters. In 2 against 2 the colours tell the sides apart:

- **You**: blue outline, a blue ring on the floor with an arrow that points at your target.
- **Your friend**: green.
- **Opponents**: red. The one you aim at carries a yellow arrow and the word TARGET. Tab changes the target.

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

Reach has a price:

- **Long** (staff, spear, trident, glaive, scythe, greatsword): they keep opponents away, but small pokes hardly stop anybody, blows up close are weaker, and a miss leaves you open for longer.
- **Light** (daggers, nunchaku, sai, claws, tonfas): your feet are quicker, so you can get inside the reach of a long weapon.
- **Heavy** (hammer, mace): strong blows, slower feet.

Against a long weapon: block the first blow or dodge it, then walk in and attack. In 2 against 2 stay out of the way of blows meant for your friend: whoever stands in the path of a weapon, a tool or a power is hurt too. Friends never hurt each other.

## The four newest fighters

| Fighter | Power and super | Throws | Protection |
|---|---|---|---|
| Zara, desert raider | Sand blast, Sandstorm | Sand knives that slow | Sand veil: softer hits, faster steps |
| Bagha, tiger spirit | Tiger pounce, Tiger hunt | Boomerang that comes back | Tiger roar: stuns everybody close |
| Nyra, crimson duelist | Blood drain, Crimson bloom | Needles that give health back | Blood pact: hits heal instead of hurt |
| Otto, bomb maker | Time bomb, Bomb rain | Bombs with a fuse | Blast vest: blows up at the attacker |

A dodge shakes off Otto's time bomb. Keep out of Nyra's reach and the drain stops.

## Play with friends on the same Wi-Fi

1. All computers join the same Wi-Fi and use the same version of the game.
2. One player chooses Play with friends on Wi-Fi, then Create a game, and picks 1 against 1 or 2 against 2.
3. The others choose Join a game and pick it from the list. If the list stays empty, choose Type the address myself and enter the address shown in the lobby.
4. In the lobby everybody can go to the other team. Computers take the free places in 2 against 2. Everybody else presses Ready, then the one who created the game picks Start the fight.
5. If Windows or macOS asks about the network, allow the game. Nothing has to be changed in the firewall: both games write to each other first, and firewalls let the answers through.

Office and guest Wi-Fis often keep computers apart, and no game can change that. In that case use a phone hotspot for everybody.

**Team word:** everybody can type the same Team word, 6 letters or more, before creating or joining a game. Then only friends who know it can join, and nobody in between can read or change anything. The game remembers it. Use one when you do not trust the Wi-Fi, and choose a word that strangers would not guess. It also helps in large networks where the list stays empty.

## Play with a friend on another Wi-Fi

The games find each other here too, without addresses or codes.

1. Everybody opens Play with friends on Wi-Fi and types the same Team word.
2. One creates a game. The others pick Join a game and see it in the list, marked "another Wi-Fi".

This works when both Wi-Fis have IPv6, which many providers give. The game says so when it cannot work. Some company networks block such connections; then use a phone hotspot for everybody.

To find each other, the games leave short notes on the free public service ntfy.sh. The notes are encrypted with your team word. Without a team word nothing is sent there. The fight itself goes directly between your computers and is always encrypted.

How it works, and what it protects against, is in [docs/PROTOCOL.md](docs/PROTOCOL.md). The game uses UDP port 27800, and 27801 to 27803 for further copies on one computer.

## Build it yourself

`cargo build --release -p shadow_powers` with a current Rust. On Linux install `libasound2-dev` first.

## Credits

Movement uses recordings from the Carnegie Mellon University motion capture database (mocap.cs.cmu.edu). Bodies start from MPFB/MakeHuman base meshes (CC0). The moon in the icon is from NASA's CGI Moon Kit (NASA's Scientific Visualization Studio). The font is Barlow Condensed (SIL Open Font License, see `crates/shadow_powers/assets/fonts/OFL.txt`).
