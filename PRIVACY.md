# Privacy

Rise of Fighters has no accounts, no advertising and no tracking. The makers of the game receive nothing about you.

## What stays on your computer

The game keeps one file, `progress.json`: the story fights you have won, the player name and the team word you typed, and whether you play in full screen. When you open Credits, it also writes `THIRD-PARTY-LICENSES.txt` there.

| System | Folder |
|---|---|
| Windows | `%APPDATA%\RiseOfFighters` |
| Linux and Mac | `~/.local/share/RiseOfFighters` |

Before version 5 the folder was called `ShadowPowers`. The game reads your progress from there once and leaves that folder as it is. Delete both folders to remove everything.

## What the game sends

**At every start:** the game asks GitHub once which version is the newest, so the home page can tell you about it. The question holds nothing about you or your computer. Like every website, GitHub sees the internet address you connect from. Without internet the game simply goes on.

**Story and fights against the computer:** nothing more.

**Play with friends on the same Wi-Fi:** the computers talk directly to each other. Your friends get your player name, your choice of fighter and weapon, your moves in the fight and the network address of your computer. This is encrypted. While you have a game open, every computer on the same network can see it: your player name and the free places.

**Team word:** only when you have typed a team word and create or search a game, the games also leave short notes at [ntfy.sh](https://ntfy.sh), a public service run by somebody else. This is how friends on another Wi-Fi find each other.

- A note holds the network addresses of your computer. If you created the game, it also holds your player name and the free places.
- The notes are encrypted with a key made from your team word. ntfy.sh cannot read them. Anybody who guesses the word can, so choose one that strangers would not think of.
- Like every website, ntfy.sh sees the internet address you connect from, and when. It says that it keeps this in its log files for up to 60 days, see [its privacy policy](https://docs.ntfy.sh/privacy/).
- The fight itself never goes through ntfy.sh.

To stop this, delete the team word on the page Play with friends.

## Downloads

The game is downloaded from GitHub, and GitHub's own privacy rules apply there.

## Questions

Open an issue on the GitHub page of the game.
