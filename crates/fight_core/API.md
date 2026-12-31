# fight_core: how the fight works for the crates that use it

The fight runs at 60 ticks per second with whole numbers only, so every computer gets the same result. Lengths are micrometres, times are hundredths of a tick (`6000` = one second), health and energy are thousandths.

## Players and teams

2 to 4 players. `team_of(player) = player % 2`: players 0 and 2 fight players 1 and 3. `MatchPhase::MatchOver { winner }`, `RoundOutcome::winner` and `Match::wins(team)` count **teams**. Friends never hurt each other. A round ends when a whole team is defeated or the time is over (60 s, in teams 120 s); two won rounds win the match.

`Fighter::target` is the opponent a fighter looks and aims at, chosen by the core. `Fighter::partner()` is the player to animate against: whoever holds or is held, otherwise the target.

## Ground

`Ground { x_um, z_um }` is a place on the round arena (radius `ARENA_RADIUS_UM`, 9 m). `Heading` is a direction; `radians()` gives 0 along +Z and a quarter turn along +X.

## Input

Every direction is seen from the fighter toward the target.

| Button | Meaning | Key in the game |
|---|---|---|
| `FORWARD`, `BACK` | toward, away | W, S |
| `LEFT`, `RIGHT` | circle around the target | A, D |
| `JUMP`, `DUCK` | | Space, C |
| `DODGE` | side step in the held direction, back without one | O |
| `BLOCK` | front only; the first 133 ms are a parry | Q |
| `ATTACK`, `KICK`, `THROW` | with `FORWARD` held: heavy attack, front kick | J, K, L |
| `POWER` | 35 energy; the super with full energy | E |
| `TOOL` | throws the fighter's own weapon | U |
| `PROTECT` | 25 energy, the fighter's own protection | I |
| `TARGET` | next opponent | Tab |

Buttons work together. A press is kept for a moment, so it also counts when it comes slightly early.

## Hits

`HitZone`: head 130 % damage, body 100 %, legs 80 % and the victim limps. Powers and throws count as body. A parry or a perfect dodge makes the next hit 30 % stronger (`empowered_centiticks`); a perfect dodge also gives 9 energy.

`Match::flying_tools()` lists thrown weapons, `Match::powers()` the running powers, `Fighter::protection` the active protection. `ToolKind::spec()` and `ProtectionKind::spec()` hold their numbers, `FighterName::{tool, protection, power, super_power}()` who has which.

`Fighter::is_hidden()`: covered by smoke, opponents cannot aim at it.

## Supers

In a duel the fight stands still while a super is charged and goes on 170 ms before it is released, so the opponent can dodge, duck or protect. In a team fight it never stands still.

## Events

`Match::advance(inputs, events)` adds what happened in the tick. `Hit` names attacker, victim, zone and place. `Reflected`, `Absorbed`, `PaidBack` tell what a protection did, `Dodged` and `DodgedPerfectly` what a dodge did, `Defeated` that one fighter is out of the round.
