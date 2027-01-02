# Whole Mage builds beside ForeverDB

This page compares the level 60 Arcane, Fire and Frost Mage builds in [ForeverDB's comparison](https://foreverdb.net/data/builds-compared/mage.json) (read 30 December 2026, client build 1.60.1.71619) against `forever-engine sim`, measures the main causes of each difference, and accounts for every Mage entry in ForeverDB's [buffs and nerfs](https://foreverdb.net/data/buffs-nerfs.json). The comparison is not a pass mark: nothing in the engine was tuned to it.

## Setup and what the engine leaves out

Each build runs for 250 seconds at 20 yards against a level 63 boss (3,731 armor), 5,000 fights (`randomSeed: 1`), as a level 60 Human Mage wearing ForeverDB's gear (`sim-defaults.json`) and slot enchants (`simdata.json` `full`: Arcanum of Rapidity on head and legs, +6 Spell Power on neck, Mystic Rugged Armor Kit on chest and feet, +16 Spell Power on wrist, +20 school power on hands, +30 Spell Power on main hand, Wisdom on Arcane off-hand and +9 Intellect on Fire/Frost off-hand). Consumables and buffs match ForeverDB's list: Flask of Supreme Power, Greater Arcane Elixir, Greater Mageblood Elixir, Elixir of Fire Power (Fire) or Frost Power (Frost), Scroll of Intellect IV, Brilliant Wizard Oil, Major Mana Potion (at 60% mana), Mana Ruby (at 75% mana), Moonkin Aura, Mana Spring Totem and Curse of the Elements. The error is the standard error of 5,000 fights, and builds within three errors of the difference share a rank. "Never cast" lists rotation spells cast under once in ten fights.

What the engine cannot take directly and what ran in its place:
- **Baked Salmon (+28 spell damage food):** absent from `consumables.jsonl`; omitted above and measured with `bonusStats` below.
- **Second Mana Ruby:** MythicSim conjures one Ruby per fight where ForeverDB allows two on its 2-minute cooldown; measured below with Mana Citrine (8007).
- **Wand:** no wand attack here, so an OOM Mage waits for mana (ForeverDB gets 23.4 DPS from Wand in Arcane, 19.6 in Fire, 14.9 in Frost).
- **Trinket uses:** Weakness Analyzer (272438) and Eye of the Beast (13968) give passive stats only; neither on-use effect is registered.
- **Arcane Brilliance:** `forever-engine` applies Arcane Brilliance (+31 Intellect, 23028) automatically, where ForeverDB leaves Arcane Intellect off (measured below).
- **Book ranks:** Forever's rules rewrite AQ20 book ranks (Fireball XII 25306, Frostbolt XI 25304, Arcane Missiles VIII 25345/25346) to 10151, 10181 and 10212/10274; ForeverDB casts the book ranks.
- **Mage Armor and Robe of the Archmage:** neither is in ForeverDB's `modelled` list, so the tables leave both off; Mage Armor is measured below.

## Level 60 builds

### Arcane

Rotation: potion, Mana Ruby, Evocation below 15% mana, Arcane Power, Presence of Mind, Pyroblast at
3 Heating Up stacks, Fire Blast, Arcane Missiles on Missile Barrage, Arcane Wrath, Arcane Blast.

| Build | Talents | Here | ForeverDB | Difference | Rank here | Rank there | Why | Never cast |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Icy Veins, Wowhead 1 | `050205203100311531-525000012001-003` | 485.3 ± 0.7 | 484.40 | +0.2% | 1 | 1 | Missile Barrage offsets no Wand, food or book rank. |  |
| ForeverDB | `053225223122311531-5-003` | 450.1 ± 0.7 | 409.59 | +9.9% | 2 | 3 | Missile Barrage is 144.1 DPS here vs 65.0 there. Precision 3/3 (+41.6 DPS) and Arcane Impact 3/3 (+15.3) lift it above Wowhead 2. | 18809 |
| Wowhead 2 | `050205220102211531-505230012001` | 414.9 ± 0.7 | 422.36 | -1.8% | 3 | 2 | No Precision or Arcane Impact; Fire talents gain less here than on ForeverDB. |  |

Removing Precision 3/3 from ForeverDB's build drops it to 408.7 (2,000 fights), below Wowhead 2's
414.9, restoring ForeverDB's order. Removing Arcane Impact 3/3 as well drops it to 393.4.

### Fire

Rotation: potion, Mana Ruby, Evocation below 15% mana, Combustion, Pyroblast on pull and at 3
Heating Up stacks, Scorch to keep 5 Fire Vulnerability stacks, Fire Blast, Fireball.

| Build | Talents | Here | ForeverDB | Difference | Rank here | Rank there | Why | Never cast |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Wowhead Scorch Deep Fire | `0502052001002-50500301230133131-003` | 491.5 ± 0.7 | 553.91 | -11.3% | 1 | 1 | No Wand, food, 2nd gem, Fireball XII or Weakness Analyzer use. |  |
| Icy Veins, Wowhead Deep Fire | `0502052001001-55500001230133031-003` | 475.8 ± 0.7 | 541.57 | -12.1% | 2 | 2 | Same setup gaps. |  |
| ForeverDB | `0500032-55500331130133131-003` | 423.1 ± 0.6 | 505.80 | -16.3% | 3 | 3 | Same setup gaps; no Arcane Meditation magnifies OOM time. |  |
| Wowhead Frostfire 2 | `050205220002201-35523001230103-002` | 394.9 ± 0.5 | 455.18 | -13.2% | 4 | 4 | Same setup gaps. | 11129 |
| Icy Veins Frostfire | `-5550000123011303-2035110301013002` | 362.4 ± 0.4 | 442.27 | -18.1% | 5 | 5 | Same setup gaps. | 11129 |
| Wowhead Frostfire 1 | `-5550000123011303-2035000311113002` | 362.4 ± 0.4 | 442.27 | -18.1% | 5 | 5 | Same setup gaps. | 11129 |

Every Fire build and tie ranks in ForeverDB's exact order.

### Frost

Rotation: potion, Mana Ruby, Evocation below 15% mana, Ice Lance on Fingers of Frost, Fire Blast,
Frostbolt (matching ForeverDB's `modelled` list, which omits Ice Barrier and Cone of Cold).

| Build | Talents | Here | ForeverDB | Difference | Rank here | Rank there | Why | Never cast |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Icy Veins AoE | `2032050030003--203502333101331201` | 452.5 ± 0.5 | 440.64 | +2.7% | 1 | 2 | 3/3 Frost Channeling (12.5s OOM) beats Raid Boss (52.2s OOM) without Mage Armor. |  |
| Wowhead Raid Boss | `2032250100003--053500020120331251` | 444.1 ± 0.5 | 455.16 | -2.4% | 2 | 1 | 0/3 Frost Channeling and 5/5 Improved Frostbolt drain mana faster without Mage Armor. |  |
| Wowhead AoE Farm | `2032050030003--250501333121301201` | 424.7 ± 0.5 | 435.05 | -2.4% | 3 | 3 | Setup gaps (no Wand, food, 2nd gem, Frostbolt XI, trinket uses). |  |
| Icy Veins CoC Arcane Med | `2032250100003--053500001121331251` | 412.5 ± 0.5 | 427.31 | -3.5% | 4 | 4 | Same setup gaps. |  |
| Wowhead Dungeon | `2032250100003--053530001100331251` | 412.5 ± 0.5 | 427.31 | -3.5% | 4 | 4 | Same setup gaps. |  |
| Icy Veins CoC Incineration | `203203-5-053500031121331251` | 398.8 ± 0.4 | 420.68 | -5.2% | 6 | 6 | Same setup gaps. |  |
| ForeverDB | `0500032--253502033120331251` | 382.4 ± 0.4 | 416.00 | -8.1% | 7 | 7 | Same setup gaps. |  |
| Icy Veins Deep Frost | `2032--153502333121331251` | 375.7 ± 0.4 | 399.62 | -6.0% | 8 | 9 | Arcane Subtlety 2/2 (15 Spell Piercing) adds +10.5 DPS here. |  |
| Wowhead Solo | `-3-253532333121331251` | 368.0 ± 0.4 | 402.28 | -8.5% | 9 | 8 | 3/5 Incineration gains +2.7 DPS, less than Arcane Subtlety here. |  |
| Wowhead PvP Boss | `203204220002--050530300121331241` | 332.3 ± 0.4 | 357.04 | -6.9% | 10 | 10 | Same setup gaps. |  |

Two neighbor swaps appear in Frost, both measured (2,000 fights):
- **Icy Veins AoE vs Wowhead Raid Boss:** giving Wowhead Raid Boss 3/3 Frost Channeling raises it from 445.0 to 463.9 (above Icy Veins AoE's 454.4), and removing Frost Channeling from Icy Veins AoE drops it to 407.5. Turning on Mage Armor also puts Wowhead Raid Boss first (508.0 vs 474.3).
- **Icy Veins Deep Frost vs Wowhead Solo:** removing Arcane Subtlety 2/2 drops Icy Veins Deep Frost from 375.4 to 364.9, below Wowhead Solo (367.6), matching ForeverDB.

## Why the results differ

ForeverDB's own build for each tree (2,000 fights a row), compared with ForeverDB's `sim-defaults.json`
breakdown (`410.1` Arcane, `504.1` Fire, `416.3` Frost; `386.7`, `484.5` and `401.4` without Wand):

| Setup | Arcane | Fire | Frost |
| --- | --- | --- | --- |
| Base (as above: no Mage Armor, no food, 1 gem) | 450.3 (124.9s OOM) | 423.6 (135.8s OOM) | 382.9 (74.7s OOM) |
| Remove Arcane Brilliance (-31 Int) | 436.0 (-14.3) | 411.8 (-11.7) | 373.5 (-9.4) |
| Base + Baked Salmon (+28 Spell Damage) | 458.3 (+8.0) | 432.1 (+8.5) | 390.8 (+7.9) |
| Base + Baked Salmon + 2nd gem (Mana Citrine) | 474.7 (+24.4) | 450.9 (+27.3) | 405.8 (+22.9) |
| Base + Mage Armor | 495.8 (+45.5) | 475.4 (+51.8) | 434.8 (+51.9) |
| Base + Mage Armor + Baked Salmon + 2nd gem | 523.7 (+73.4) | 504.3 (+80.7) | 461.7 (+78.8) |
| ForeverDB (with Wand / without Wand) | 410.1 / 386.7 | 504.1 / 484.5 | 416.3 / 401.4 |

Measured causes by tree:
- **Arcane:** Arcane Missiles deals 144.4 DPS here against 65.0 on ForeverDB (2.2x), Arcane Wrath 112.0 vs 152.1, Arcane Blast 102.3 vs 84.5 and Fire Blast 91.6 vs 84.9. Removing Missile Barrage drops Arcane from 495.8 to 309.4 (-186.4 DPS with Mage Armor). Likely untested causes of the split: ForeverDB's Arcane Missiles proc/cost/Clearcasting model and Arcane Blast stack handling.
- **Fire:** Baked Salmon (+8.5) and a second gem (+18.8) bring Fire to 450.9 without Mage Armor (33.6 below ForeverDB's non-wand 484.5, 53.2 below 504.1 with Wand 19.6). Adding Mage Armor reaches 504.3 (Fireball 170.2 vs 160.4, Pyroblast 108.1 vs 111.2, Fire Blast 104.6 vs 94.1, Scorch 58.1 vs 59.5, Ignite 63.2 vs 58.9). Likely untested causes for the non-Mage-Armor gap: Fireball XII (546 vs 510 base), Weakness Analyzer's on-use crit buff, and Fire Power's counted effects (marked Speculation on ForeverDB).
- **Frost:** Baked Salmon (+7.9) and a second gem (+15.0) reach 405.8, within 1.1% of ForeverDB's non-wand 401.4 (Frostbolt 311.7 vs 306.9, Fire Blast 44.9 vs 63.0, Ice Lance 49.2 vs 31.1). Putting Fire Blast ahead of Ice Lance on their shared 8s cooldown flips their split to 61.3 / 16.0 and drops DPS from 382.9 to 353.8. Casting Ice Barrier and 5-stack Winter's Chill Cone of Cold (omitted by ForeverDB) lifts Frost from 382.9 to 411.3 (+28.4 DPS). Likely untested causes of the remaining split: whether ForeverDB shares the Fire Blast/Ice Lance cooldown, casts Frostbolt XI (435 vs 397 base) and uses Eye of the Beast's on-use hit buff.

## Every Mage entry in ForeverDB's buffs and nerfs

All 111 Mage entries (46 ability, spell and talent groups) in
[buffs-nerfs.json](https://foreverdb.net/data/buffs-nerfs.json), checked against client build
1.60.1.71619 (`simdata.json`):

| Entry (ID) | Status | Detail |
| --- | --- | --- |
| Pyroblast (105790, 11366..18809), Fire Blast (10199), Fireball (25306), Scorch (10207), Arcane Missiles (25345, 7268..25346) | Modelled | Direct damage pinned to client 71619 at all ranks (`tests/mage_tuning_20261222.rs`; covers 70291 and 71619). |
| Arcane Blast (105806, 400574..1239700), Arcane Wrath (113627, 1326079..1326082) | Modelled | Damage pinned to 71619 at all ranks; Blast 1.5s/0.429/12% Int/+100% cost/18s; Wrath trainer copy removed in 70532. |
| Frostbolt (25304), Cone of Cold (10161) | Already right / missing | Damage matches 71619 (70291 Frostbolt already in `spells.jsonl`); Cone of Cold's 70425 4-target slow missing (targets do not move). |
| Ice Armor (10220), Frost Armor (7301) | Already right / missing | Ice Armor (290..560 armor, 6..15 Frost res) and Frost Armor (30/110/200) match 71619 (70425 quiet aura-type change only); engine models Ice Armor (level 30+) only. |
| Frost Blast (1326055, 3 ranks) | Already right | Removed in 70707; absent from 71619 and trainer data (`forever-sim` refuses it unless in `known_spells`). |
| Fire Ward (10225), Frost Ward (28609), Mana Shield (10193) | Missing | 70658 (+10% Frost SP on Frost Ward) and 11 Dec lower-rank absorb rows sit in `hotfix_113554`, but none of the three spells is implemented. |
| Ice Barrier (105762, 11426..13033), Ice Lance (105767, 1312002..1240047) | Modelled | Ice Barrier +15%/+5% Frost damage and 11 Dec absorbs (pushback immunity missing); Ice Lance +300% Frozen and 8s shared Fire Blast CD. |
| Accelerant (105795), Arcane Resilience (105802), Combustion (105781), Critical Mass (105784), Fire Power (105782), Heating Up (105786), Improved Fire Blast (105797), Incineration (105796), Missile Barrage (105809, ex-105802), Elemental Precision -> Precision (105778) | Modelled | All live 71619 ranks, renames, cooldowns and procs modelled and covered by `forever_sim::mage_tests`. |
| Arcane Focus (105814), Piercing Ice (105773), Frost Channeling (105772), Improved Frostbolt (105779), Improved Scorch (105788) | Already right | First two removed in 70707/70658 and absent from Forever trees; last three had tree-move/tooltip/icon edits only and are modelled. |
| Winter's Chill (105763), Frost Warding (105780), Improved Blizzard (105771) | Modelled / missing | Core effects modelled; missing: 71346 lower-rank Frostbolt cast-time penalty on Winter's Chill (no client number, affects only ranks below 35), Frost Ward half of Frost Warding (no spell), and Blizzard slow (targets do not move). |
| Frostbite (105774) | Modelled | Can freeze targets with `target_freezable: true`. |
| Arctic Reach (105770), Improved Channeling (105813), Permafrost (105776) | Missing | Range/radius not checked in compact CLI; targets do not move; Mage casts lack pushback. |
