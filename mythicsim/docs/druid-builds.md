# Whole Druid builds beside ForeverDB

`fixtures/druid_builds.py` runs a full build for each Druid role through `forever-sim`. This page
keeps its output of 29 December 2026 and explains where the results differ from
[ForeverDB's](https://foreverdb.net/sim/druid/feral). The comparison is not a pass mark: nothing in
the engine was tuned to it. The same builds run in CI, in `druid_tests.rs`.

```bash
python3 fixtures/druid_builds.py --bin mythicsim/target/release/forever-sim \
    --engine mythicsim/target/release/forever-engine
```

## Results

The talents, gear and rotations are ForeverDB's: its best build at 60
([builds compared](https://foreverdb.net/data/builds-compared/druid.json)) and its default builds at
30 and 40 ([results by level](https://foreverdb.net/data/sim-defaults.json)). Balance and the cat are
damage a second, the bear is threat a second and Restoration is healing a second. The error is the
standard error of ten runs of 1,000 fights.

| Role | Level | Talents | Here | ForeverDB | Difference |
| --- | --- | --- | --- | --- | --- |
| Balance | 30 | `5032220114001` | 123.2 ± 0.0 | 124.0 | -1% |
| Balance | 40 | `5032220115001351` | 224.1 ± 0.2 | 219.4 | +2% |
| Balance | 60 | `5532220115001351--5253` | 343.8 ± 0.2 | 708.79 | -51% |
| Cat | 30 | `-5520000202300101` | 90.7 ± 0.1 | 84.6 | +7% |
| Cat | 40 | `-5520000202310212501` | 148.4 ± 0.1 | 123.6 | +20% |
| Cat | 60 | `050022-53200032123012124001-055` | 343.6 ± 0.1 | 548.59 | -37% |
| Bear | 30 | `-5520000202300101` | 105.4 ± 0.1 | 66.5 | +58% |
| Bear | 40 | `-5520000202310212501` | 281.8 ± 0.3 | 133.3 | +111% |
| Bear | 60 | `050022-50230302123110124011-055` | 739.4 ± 0.2 | 528.17 | +40% |
| Restoration | 30 | `5--50530020001` | 131.0 ± 0.1 | 90.2 | +45% |
| Restoration | 40 | `503--505300500311` | 205.9 ± 0.1 | 143.8 | +43% |
| Restoration | 60 | `552022011--0553005103113051` | 335.1 ± 0.1 | 357.91 | -6% |

No build is refused. The script also lists spells cast less than once in ten fights. There is one
at 30 and at 40: the cat's Ferocious Bite, because it rarely has five combo points while Rip is up.
ForeverDB's cat gets 0.7% and 1.6% of its damage from it.

## Why they differ

### Balance and the cat at 60: the raid setup

ForeverDB adds raid buffs, consumables and enchants at 60, and `forever-sim` has no field for them.
This table adds them a step at a time through `forever-engine`, with 10,000 fights a cell. The
second row also stands the caster 20 yards away and the cat 5, where `forever-sim` has none.

| Setup, each row added to the last | Balance | Cat |
| --- | --- | --- |
| As forever-sim sends it | 343.8 | 343.6 |
| Level 63 boss, distance, raid debuffs, length ±10% | 354.8 | 396.1 |
| Party buffs | 431.1 | 481.2 |
| Flask, elixirs, mana potion | 647.3 | 520.5 |
| Enchants | 710.9 | 532.0 |
| ForeverDB's result | 708.79 | 548.59 |

With all of it Balance is within 1% of ForeverDB and the cat within 3%. The scrolls, the
food and all the cat's enchants but its weapon's are left out.

### The cat while levelling: Rake

Damage a second by ability, from 500 fights here and ForeverDB's own breakdown:

| Ability | 30 here | 30 there | 40 here | 40 there |
| --- | --- | --- | --- | --- |
| White hits | 35.5 | 41.1 | 52.8 | 56.5 |
| Rake | 20.9 | 9.5 | 36.1 | 13.5 |
| Rip | 17.3 | 16.8 | 30.7 | 25.9 |
| Shred | 17.0 | 16.6 | 28.5 | 25.8 |
| Ferocious Bite | 0.0 | 0.6 | 0.0 | 1.9 |

Rake is the main cause. White hits are 7 to 14% lower here, and why isn't settled. ForeverDB's
[cat](https://foreverdb.net/js/sim/specs/druid.js) gives its bleed no attack power. Here the hit and
each tick take 6.5%, measured in a combat log ([mechanics](mechanics.md)), so MythicSim's is
followed. At 40 the build has Rend and Tear, which raises the bleeds here and only the hits there.

### The bear: Bear Form's threat

Bear Form multiplies threat by 2.15 here, from Blizzard's notes of 2 November 2026. ForeverDB uses 1.3
and marks it Speculation. Both use the same multipliers for Maul and Lacerate. At ForeverDB's 1.3 the
results here would be 63.7, 170 and 447, against 66.5, 133.3 and 528.17:

- **At 40** the bear also casts more Mauls. Rage from a hit taken comes from the damage before armor
  here, measured in a combat log, and from the damage after it on ForeverDB.
- **At 60** ForeverDB's bear has six raid buffs that `forever-sim` can't give.

### Restoration: what it casts

`forever-sim` heals one target without a pause, whether or not it is hurt. ForeverDB's healer keeps
a group alive, so it casts about as often but spreads Rejuvenation over the group, where the one
here casts Regrowth, the bigger heal.

| | 30 here | 30 there | 40 here | 40 there |
| --- | --- | --- | --- | --- |
| Regrowth casts a fight | 7.6 | 4.6 | 8.6 | 5.6 |
| Rejuvenation casts a fight | 6.0 | 10.7 | 5.0 | 10.8 |
| Swiftmend casts a fight | 5.0 | 2.6 | 4.1 | 1.3 |
| Regrowth, healing a cast | 771 | 714 | 1,091 | 980 |
| Rejuvenation, healing a cast | 300 | 225 | 581 | 399 |
| Swiftmend, healing a cast | 428 | 419 | 780 | 774 |

Healing includes overhealing. Rejuvenation is worth less a cast there, and why isn't settled.
ForeverDB's results at 30 and 40 include overhealing. Its result at 60 leaves it out, for a group that
takes twice the usual damage, so the two at 60 don't compare directly.

## The abilities no talent slice covered

Each was held against [ForeverDB's client data](https://foreverdb.net/data/simdata.json) for its
damage, cost, cast time and duration, at every rank.

| Ability | Result | Numbers at the last rank |
| --- | --- | --- |
| Wrath | matches | 91 and 57.1% of spell power, 2 sec |
| Starfire | matches | 471 at 58, 3.5 sec |
| Hurricane | matches | 132 and 3% of spell power a second to each target, 1,495 mana, 10 sec |
| Moonkin Aura | matches | 3% critical strike |
| Faerie Fire | matches | 505 armor, 40 sec |
| Thorns | matches | 18 damage |
| Mark and Gift of the Wild | match | 385 armor, 16 to each stat, 27 to each resistance |
| Demoralizing Roar | matches | 193 attack power, 30 sec |
| Frenzied Regeneration | matches | up to 10 Rage a second, 1% of maximum health a point, 10 sec |
| Bear Form, Dire Bear Form | differ | threat x2.15 here and x1.3 there, as above |
| Cat Form | matches | 100 Energy, 1 sec swing |
| Claw | matches | 140% weapon damage and 115 |
| Shred | matches | 200% weapon damage and 80 |
| Ravage | matches | 435% weapon damage and 98 |
| Rip | fixed | ranks 1 to 5 ticked 19 to 25% low; 19 and 31.9 a combo point at rank 6 was right |
| Rake | fixed | ranks 1 to 3 were 15 to 20% low; 76 and 42 a tick at rank 4 was right |
| Ferocious Bite | fixed | ranks 2 to 4 were 17 to 20% low, and rank 1 (level 24) was missing |
| Poised | fixed in CCP-1574 | 10 Energy, from level 32 |
| Pounce | missing | the engine doesn't cast it; its last rank bleeds for 31 a tick |

Aquatic Form and Travel Form do nothing in a fight.

ForeverDB gives a level 60 Druid the last ranks of Starfire (25298, 533 damage) and Ferocious Bite
(31018, 102 and 181 a combo point). The engine leaves both out: Starfire's comes from a raid book, and
none of the Druid spellbooks it was checked against has Ferocious Bite's
(`prepare::spelldata::book_ranks`).
