# fight_core: public API changes for version 1

## Input

`Buttons` is now a `u16` with nine buttons. `Buttons::SUPER` is gone.

| Constant | Bit | Key |
|---|---|---|
| `LEFT` / `RIGHT` | 1 / 2 | A / D |
| `JUMP` | 4 | W |
| `DUCK` | 8 | S |
| `BLOCK` | 16 | Q |
| `ATTACK` | 32 | J |
| `KICK` | 64 | K |
| `POWER` | 128 | E |
| `THROW` | 256 | L |

`Buttons::ALL`, `Buttons::from_bits(u16)` (unknown bits are dropped), `bits() -> u16`.
`POWER` with full energy (100_000) starts the super, otherwise the normal power (35_000).

## Choosing fighters

```rust
pub struct FighterChoice { pub fighter: FighterName, pub weapon: Weapon, pub health_percent: i32 }
FighterChoice::new(fighter, weapon)          // health_percent: 100
Fighter::full_health_milli(&self) -> i32     // use this as the full length of the health bar
pub health_percent: i32                      // on Fighter; kept between 10 and 1000
```

Every fighter can use every weapon and both players can pick the same fighter.

New names, appended in this order:

- `FighterName`: `Veer`, `Ishani`, `Morgan`, `Kaal` (`ALL` has 12)
- `Weapon`: `Mace`, `Trident`, `Sabres`, `Greatsword` (`ALL` has 14)
- `PowerKind`: `SunFlare`, `SolarRain`, `SpiritTrident`, `TridentRain`, `TideWave`, `Maelstrom`, `VoidPull`, `Eclipse`
- `BotLevel`: `Beginner`, `Easy`, `Normal`, `Hard`, `Master` (weakest to strongest)

## Fighter

```rust
pub enum FighterState { Stand, Strike, Cast, Super, Charging, Stunned, Throwing, Held, Lifted, Fallen, GettingUp, Victory }
pub is_ducking: bool            // only in Stand
pub is_holding_opponent: bool   // only in Throwing
pub damage_dealt_milli: i32     // over the whole match
StrikeSpec::is_high: bool       // passes over a ducking fighter
HitSource::Throw
```

- Duck: `state == Stand && is_ducking`. No walking or jumping while ducked.
- Block wins when `BLOCK` and `DUCK` are held together.

## Throw timeline

`state_centiticks` counts from the start of `Throwing` and restarts at 0 when the opponent is grabbed. 1 ms = 6 centiticks.

| Moment | Thrower | Victim |
|---|---|---|
| 0-130 ms | `Throwing`, startup | any state |
| 130-180 ms | `Throwing`, can catch | grabbed: `Held` |
| up to 560 ms after a miss | `Throwing`, recovering | free |
| 0-200 ms after the grab | `Throwing`, `is_holding_opponent` | `Held`, on the ground, can escape |
| 200-330 ms | same | lifted to 1.0 m |
| 330-450 ms | same | swung down |
| 450 ms | `Throwing`, `is_holding_opponent == false`, 250 ms follow-through | `Fallen` |

The core moves the victim: draw it at its own `x_um` and `height_um`.
`throws::{THROW_HOLD_CENTITICKS, THROW_MISSED_CENTITICKS}` are public.
After an escape both fighters are `Stunned` for 200 ms and slide apart.

## Match

```rust
pub enum MatchDecider { Wins, DamageDealt, CoinToss }
Match::is_sudden_death(&self) -> bool
fight::SUDDEN_DEATH_HEALTH_PERCENT: i32          // 25
```

After two drawn rounds the next round is sudden death: both start at 25 % of their own full health.
If it is drawn too, the match ends at once by damage dealt, then by a seeded coin.

## Events

```rust
RoundStarted { round: u32, is_sudden_death: bool }          // field added
MatchEnded { winner: usize, decided_by: MatchDecider }      // field added
ThrowStarted { player }    // new
Grabbed { player }         // new, player is the thrower
ThrowEscaped { player }    // new, player got free; sent for both when two throws meet
Hit { source: HitSource::Throw, .. }                        // the slam
```
