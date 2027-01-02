# Shaman builds

## Rank audit before extending the CLI

[ForeverDB class data](https://foreverdb.net/data/classes.json), 1 January 2027.
Values run from rank one to maximum. The twelve talents through level 26 already have
CLI tests on the base branch. The remaining rows identify what to check across the
three slices.

| Tree | Talent | ForeverDB ranks | Engine on the base branch |
| --- | --- | --- | --- |
| Elemental | Convection | -2/4/6/8/10% Shock, LB, CL mana | Matches, static cost mod |
| Elemental | Concussion | +1/2/3/4/5% LB, CL, ES damage | Matches, static damage mod |
| Elemental | Elemental Devastation | +3/6/9% melee crit for 10 s on spell crit | Matches, delayed proc aura |
| Elemental | Reverberation | -0.2/0.4/0.6/0.8/1.0 s Shock CD | Matches, static cooldown mod |
| Elemental | Elemental Alacrity | -0.17/0.33/0.50 s LB, CL cast | Matches, static cast mod |
| Elemental | Call of Flame | +5/10/15% Fire Totem, FS, FN; +3/6/9 s FS | Matches, damage and tick mods |
| Elemental | Elemental Focus | 10% Clearcasting (-100% next damage spell) | Matches, proc aura |
| Elemental | Elemental Warding | -3/7/10% Fire, Frost, Nature damage taken | Matches, school taken multiplier |
| Elemental | Trial by Fire | +10/20% FN, -2/4 s FN CD, +10/20 s Magma | Talent matches; Fire Nova export hardcodes rank 5 (408428) below 52 |
| Elemental | Eye of the Storm | 23/47/70% LB, CL pushback resist | No Shaman pushback modelled |
| Elemental | Earthbound | Earthbind Totem roots 5 s | No Earthbind Totem or movement |
| Elemental | Elemental Reach | +3/6 yd LB, CL, FN range | Range mod on LB, CL, FS; no distance input in compact CLI |
| Elemental | Call of Thunder | +5% LB, CL crit; -50% LB, CL mana | Matches under Forever rules (slot `lava_burst`) |
| Elemental | Lightning Overload | 10/20/30% half-damage free zero-threat copy | Matches under Forever rules (hotfix curve) |
| Elemental | Elemental Fury | +20/40/60/80/100% crit damage bonus | Matches, static crit multiplier |
| Elemental | Lightning Mastery | -0.5 s LB cast, 0 s CL CD for 15 s (2 m CD) | Matches under Forever rules (slot `elemental_mastery`) |
| Enhancement | Earth's Grasp | +25/50% Stoneclaw HP, +10/20% Earthbind radius | Neither totem modelled |
| Enhancement | Thundering Strikes | +1/2/3/4/5% all crit | Matches, static crit mod |
| Enhancement | Ancestral Knowledge | +2/4/6/8/10% Intellect | Matches, stat multiplier |
| Enhancement | Guardian Totems | +10/20% Stoneskin/Windwall, -1/2 s Grounding | None of those totems modelled |
| Enhancement | Mental Dexterity | 33/66/100% Intellect to AP | Matches under Forever rules |
| Enhancement | Improved Lightning Shield | +5/10/15% Lightning Shield orb damage | Matches, static damage mod on orb |
| Enhancement | Elemental Weapons | +7/13/20% RB, +13/27/40% WF, +5/10/15% FT/FB | Matches, imbue modifiers |
| Enhancement | Shamanistic Focus | -45% Shock, Lightning Shield mana | Matches, static cost mod |
| Enhancement | Anticipation | +2/4/6% Dodge | Matches, Dodge rating |
| Enhancement | Toughness | +2/4/6/8/10% Stamina | Matches, Stamina multiplier |
| Enhancement | Flurry | +6/12/18/24/30% attack speed for 3 swings | Matches under Forever rules (hotfix curve) |
| Enhancement | Stormstrike | 100% weapon dmg, +20% next LB/CL/ES (8 s CD) | Matches, talent ladder |
| Enhancement | Improved Ghost Wolf | -1/3 s Ghost Wolf cast, indoors | Ghost Wolf not modelled |
| Enhancement | Spirit Weapons | Parry, -30% threat (+30% with Rockbiter) | Matches, parry and threat multipliers |
| Enhancement | Mental Quickness | 15/30% Intellect to spell damage and healing | Matches; healing power aura added under Forever rules |
| Enhancement | Improved Stormstrike | 50/100% chance for 50% casting regen and dodge/parry reset | Matches, proc and reset auras |
| Enhancement | Maelstrom Weapon | +1/3/5/7/9% spell hit; 6/7/8/9/10 PPM, -20% LB cast/cost, +3/6/9/12/15% dmg/stack | Matches under Forever rules |
| Enhancement | Rage of the Farseer | +30% attack speed for 25 s (3 m CD) | Matches, major cooldown |
| Restoration | Improved Healing Wave | -0.1/0.2/0.3/0.4/0.5 s Healing Wave cast | Matches, static cast mod on Restoration heals |
| Restoration | Tidal Focus | -2/4/6/8/10% heal mana, +1/2/3/4/5% hit | Matches, hit and heal cost |
| Restoration | Mindfulness | 17/33/50% casting mana regen | Matches, casting regen |
| Restoration | Natural Grace | -5/10/15% spell threat | Matches, spell threat mod |
| Restoration | Totemic Focus | -5/10/15/20/25% totem mana | Matches, totem cost mod |
| Restoration | Improved Reincarnation | -10/20 m CD, +2/4% max health, +10/20% revive | Health multiplier modelled |
| Restoration | Ancestral Healing | +8/17/25% target armor for 15 s on heal crit | Matches on Restoration heals; immediate armor stat proc |
| Restoration | Healing Focus | 23/47/70% heal pushback resist | Matches on Restoration cast-time heals |
| Restoration | Water Shield | 3 globes, 2% max mana on spell crit or hit taken (3.5 s ICD) | Matches under Forever rules |
| Restoration | Tidal Mastery | +1/2/3/4/5% heal crit | Matches on Restoration heals |
| Restoration | Restorative Totems | +5/10/15/20/25% Mana Spring, +10/20/30/40/50% Healing Stream | Matches on both totems |
| Restoration | Mana Tide Totem | 110/166/246/363 mana per 3 s for 12 s (5 m CD) | Matches; resolves known rank from `known_spells` or level |
| Restoration | Healing Way | +8/17/25% Healing Wave | Matches, multiplicative with Purification |
| Restoration | Nature's Swiftness | Next Nature cast instant (3 m CD) | Matches under Forever rules |
| Restoration | Purification | +2/4/6/8/10% healing; -0.1..0.5 s HW/CH cast | Matches on Restoration heals |
| Restoration | Riptide | 445 HoT over 15 s, +50% Chain Heal | Matches under Forever rules |

All 50 Shaman talents (16 Elemental, 18 Enhancement, 16 Restoration) are accepted by
`forever-sim`.

## Elemental and Enhancement builds at 30 and 40

There is no sourced Shaman levelling rotation. Elemental runs use explicit short
rotations with Flame Shock, Searing Totem, Lightning Bolt and (at 40) Chain Lightning
and Lightning Mastery. Enhancement runs use Windfury Weapon with Stormstrike, Flame Shock,
Earth Shock and (at 40) five-stack Maelstrom Lightning Bolt and Rage of the Farseer.

## Level 60 comparison

Run `python3 mythicsim/tools/shaman_builds.py` from the repository root with the
release CLI built. The eight unique Elemental builds, seven unique Enhancement
builds and four unique Restoration builds come from
[ForeverDB compared Shaman builds](https://foreverdb.net/data/builds-compared/shaman.json)
(1 January 2027, client build 71619). Master builds duplicate Wowhead Shamanistic
Focus 1 (Elemental), Wowhead raid (Enhancement) and Icy Veins / Wowhead raid 1
(Restoration); Wowhead Shamanistic Focus 2 duplicates Wowhead raid (Elemental),
Wowhead raid 1 duplicates Icy Veins (Restoration), and Wowhead dungeon duplicates
Wowhead raid 2 (Restoration).

Each spec uses ForeverDB's [published default gear and priority](https://foreverdb.net/data/sim-defaults.json)
over a 250 second fight: Elemental keeps Searing Totem and Flame Shock V (`10448`) up
and fills with Lightning Bolt (`15208`); Enhancement imbues Windfury Weapon, keeps
Windfury Totem, Searing Totem and Flame Shock V up, casts Stormstrike on cooldown,
casts Lightning Bolt at five Maelstrom Weapon stacks and casts Earth Shock above 40%
mana. The CLI caps the target at 62 and runs unbuffed. ForeverDB targets 63 with full
raid buffs, consumables, enchants and (for Elemental) Weakness Analyzer, so absolute
DPS measures different conditions.

Here the error is the standard error of ten independent 500-fight batch means (start
seeds 1, 501, ..., 4501, spaced by the iteration count). For each
pair, compare ForeverDB's gap against three times the quadrature sum of its published
errors; a separated pair agrees when the ten paired differences here have the same
sign and exceed three standard errors. Nothing was tuned.

### Elemental

| Build | Talents | ForeverDB | Here |
| --- | --- | --- | --- |
| Wowhead Shamanistic Focus 1 | `4500331023101351-05500001-053` | 729.85 ± 0.231 | 325.92 ± 0.258 |
| Icy Veins max throughput | `5500331023001351-053-053020001` | 728.98 ± 0.230 | 304.72 ± 0.324 |
| ForeverDB dungeon | `5505331023021351-052-05` | 728.68 ± 0.228 | 246.98 ± 0.217 |
| Icy Veins PvP/leveling | `5500331023101351-052-053002001` | 728.60 ± 0.230 | 301.68 ± 0.296 |
| Wowhead raid | `3500331023101351-04-053150001001` | 721.84 ± 0.227 | 290.27 ± 0.276 |
| Icy Veins raid support | `4500331023001351-04-053150001001` | 721.78 ± 0.227 | 293.22 ± 0.211 |
| Wowhead Shamanistic Focus 3 | `0505301303121351-2522000130012` | 659.83 ± 0.248 | 226.87 ± 0.204 |
| Wowhead Ele/Resto hybrid | `050530120312134--05300213140101` | 657.15 ± 0.202 | 236.58 ± 0.154 |

20 of 23 separated pairs agree. All three reversals (`ForeverDB dungeon` vs `Wowhead raid`,
`ForeverDB dungeon` vs `Icy Veins raid support`, and `Wowhead Shamanistic Focus 3` vs
`Wowhead Ele/Resto hybrid`) pit a 0/3 Mindfulness build against a 3/3 Mindfulness build.
ForeverDB's fully buffed run includes Greater Mageblood Elixir, Mana Spring Totem,
Major Mana Potion, Baked Salmon and Scroll of Intellect IV; without those buffs in a
250 second unbuffed replay, builds without Mindfulness go out of mana early, making
50% casting regeneration worth 10 to 50 DPS and outweighing extra crit or Intellect.

### Enhancement

| Build | Talents | ForeverDB | Here |
| --- | --- | --- | --- |
| Wowhead raid | `053303102-053030310051212151-01` | 657.53 ± 0.290 | 299.93 ± 0.340 |
| Icy Veins endgame PvE | `053303102-055030110051212251` | 651.20 ± 0.290 | 305.04 ± 0.310 |
| Icy Veins solo/dungeon | `503001-055030110051212251-053` | 650.66 ± 0.269 | 323.39 ± 0.289 |
| ForeverDB dungeon | `05-055230310551012251-05` | 644.94 ± 0.290 | 288.84 ± 0.273 |
| Wowhead dungeon | `053303102-053030310031202251-03` | 640.35 ± 0.283 | 293.83 ± 0.235 |
| Wowhead PvP 1 | `05350310001-2502300130212122-050002` | 568.72 ± 0.266 | 224.91 ± 0.186 |
| Wowhead PvP 2 | `-0512300131012-0530523315003101` | 542.36 ± 0.248 | 206.35 ± 0.224 |

17 of 20 separated pairs agree. Three pairs reverse:

- `Wowhead raid` vs `Icy Veins endgame PvE` (`-5.111 ± 0.433` here vs `+6.33` on ForeverDB)
  and `Wowhead raid` vs `Icy Veins solo/dungeon` (`-23.460 ± 0.424` vs `+6.87`): ForeverDB
  does not model Improved Stormstrike and gives full raid mana buffs, so Wowhead's 3/3 vs
  1/3 Elemental Weapons wins there. Here Improved Stormstrike is modelled (2/2 vs 1/2
  doubles its 50% casting regeneration procs), Icy Veins also adds 5/5 vs 3/5 Ancestral
  Knowledge (and 5/5 Convection plus 3/3 Mindfulness in solo/dungeon), and without raid
  mana buffs that extra mana funds more Earth Shocks above 40% mana while 1/5 Tidal Focus
  adds less hit at target level 62 than at 63.
- `ForeverDB dungeon` vs `Wowhead dungeon` (`-4.987 ± 0.255` here vs `+4.59` on ForeverDB):
  ForeverDB does not model Elemental Devastation or Elemental Focus in Enhancement
  (`modelled: false`), whereas `forever-sim` models both (plus Reverberation and Call of
  Flame), and 5/5 vs 3/5 Tidal Focus has less hit headroom at level 62 than at 63.

### Restoration

Restoration uses ForeverDB's published level 60 healer gear and spells over a 180 second
fight: keep Water Shield up, drop Mana Tide Totem at or below 75% mana, use Nature's
Swiftness on cooldown, keep Riptide up and fill with Chain Heal. ForeverDB's level 60
healing comparison leaves out overhealing for a group taking damage and adds raid buffs
and a mana potion; `forever-sim` heals continuously without pause or raid buffs, so
absolute HPS measures different conditions. Nothing was tuned.

| Build | Talents | ForeverDB | Here | Difference |
| --- | --- | --- | --- | --- |
| Wowhead PvP | `-2552000100002-3530003315013151` | 366.02 ± 0.138 | 371.82 ± 0.155 | +1.6% |
| Icy Veins / Wowhead raid 1 | `-055-5530003315513151` | 365.95 ± 0.139 | 371.82 ± 0.155 | +1.6% |
| Wowhead raid 2 / dungeon | `-2552000100002-5530003115013151` | 365.95 ± 0.139 | 371.82 ± 0.155 | +1.6% |
| ForeverDB healing | `--5533523315513151` | 359.41 ± 0.174 | 345.13 ± 0.215 | -4.0% |

Pairs too close to rank on ForeverDB (gap within 3 SE): `Wowhead PvP` vs `Icy Veins /
Wowhead raid 1` (`+0.07` vs `0.588`), `Wowhead PvP` vs `Wowhead raid 2 / dungeon`
(`+0.07` vs `0.588`), and `Icy Veins / Wowhead raid 1` vs `Wowhead raid 2 / dungeon`
(`+0.00` vs `0.590`). Those three builds share every modelled throughput talent and tie
exactly here (`371.82`).

3 of 3 separated pairs agree. On seed 1 (500 fights), removing Ancestral Knowledge (5/5
to 0/5) from `Icy Veins / Wowhead raid 1` lowers healing from `371.92` to `357.01`,
removing Thundering Strikes (5/5 to 0/5) lowers it to `355.99`, and removing both lowers
it to `344.58`, accounting for the entire gap to `ForeverDB healing` (which spends those
10 points on Totemic Focus, Natural Grace and Improved Reincarnation).
