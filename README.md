# Shadow Powers

A 3D shadow fighting game in round arenas. Play the story, fight the computer, or play with your friends on the same Wi-Fi: 1 against 1 or 2 against 2, up to four players.

12 fighters, each with an own power, super, thrown weapon and protection. 14 weapons, 6 arenas. Only the keyboard is needed; your fighter always aims at the opponent.

## Download

Take the file for your system from the [latest release](../../releases/latest):

| System | File | First start |
|---|---|---|
| Windows | `ShadowPowers-windows.exe` | See "Windows blocks the game" below if it does not open. |
| Linux (64-bit Intel or AMD) | `ShadowPowers-linux` | `chmod +x ShadowPowers-linux`, then run it. |
| Mac | `ShadowPowers-mac.zip` | Right-click the app, choose Open. |

### Install with one command

Windows: open PowerShell and paste this. It puts the game on your desktop and starts it.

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

Keys work together, for example D and Q to circle while you block.

## How to win

- Head hits hurt most. Leg hits hurt less, but the opponent limps for a moment.
- A parry or a dodge at the last moment makes your next hit stronger.
- Block covers only the front. Walk around a blocking opponent, or throw them with L.
- Keep 25 energy for your protection when the opponent's bar is full.
- Every protection is different: some burn, freeze or poison the attacker, some throw powers back, Kenji's smoke hides him, Ishani heals her friend too.

## Play with friends on the same Wi-Fi

1. All computers join the same Wi-Fi and use the same version of the game.
2. One player chooses Play with friends on Wi-Fi, then Create a game, and picks 1 against 1 or 2 against 2.
3. The others choose Join a game and pick it from the list. If the list stays empty, choose Type the address myself and enter the address shown in the lobby.
4. In the lobby everybody can go to the other team. Computers take the free places in 2 against 2. The fight starts when everybody is ready.
5. If Windows asks about the network, allow the game. If a friend still cannot join, open PowerShell as administrator on the computer that created the game and run `New-NetFirewallRule -DisplayName "Shadow Powers" -Direction Inbound -Protocol UDP -LocalPort 27800,27801 -RemoteAddress LocalSubnet -Action Allow -Profile Any`.

Office and guest Wi-Fi often stops computers from seeing each other. In that case use a phone hotspot.

## Build it yourself

`cargo build --release -p shadow_powers` with a current Rust. On Linux install `libasound2-dev` first.

## Credits

Movement uses recordings from the Carnegie Mellon University motion capture database (mocap.cs.cmu.edu). Bodies start from MPFB/MakeHuman base meshes (CC0). The font is Barlow Condensed (SIL Open Font License, see `crates/shadow_powers/assets/fonts/OFL.txt`).
