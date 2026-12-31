# Shadow Powers

A 1v1 shadow fighting game. Play the story, fight the computer, or fight a friend on the same Wi-Fi.

12 fighters with their own ability and super, 14 weapons, 6 arenas.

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
| W | Jump |
| A, D | Walk |
| S | Duck (high attacks pass over you) |
| Q | Block (a block just before the hit is a parry) |
| E | Ability; super when the energy bar is full |
| J | Weapon attack; press again for a combo, hold forward for a heavy attack |
| K | Kick; hold forward for a front kick |
| L | Grab and throw, also through a block; press L quickly to escape a grab |
| Esc | Pause or leave |

## Play with a friend on the same Wi-Fi

1. Both computers join the same Wi-Fi and use the same version of the game.
2. One player chooses Play with a friend on Wi-Fi, then Create a game.
3. The other player chooses Join a game and picks it from the list. If the list stays empty, choose Type the address myself and enter the address shown in the lobby.
4. If Windows asks about the network, allow the game. If your friend still cannot join, open PowerShell as administrator and run `New-NetFirewallRule -DisplayName "Shadow Powers" -Direction Inbound -Protocol UDP -LocalPort 27800,27801 -RemoteAddress LocalSubnet -Action Allow -Profile Any`.

Office and guest Wi-Fi often stops computers from seeing each other. In that case use a phone hotspot.

## Build it yourself

`cargo build --release -p shadow_powers` with a current Rust. On Linux install `libasound2-dev` first.

## Credits

Movement uses recordings from the Carnegie Mellon University motion capture database (mocap.cs.cmu.edu). Bodies start from MPFB/MakeHuman base meshes (CC0). The font is Barlow Condensed (SIL Open Font License, see `crates/shadow_powers/assets/fonts/OFL.txt`).
