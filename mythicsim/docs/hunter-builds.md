# Whole Hunter builds beside ForeverDB

This page compares the level 60 Beast Mastery, Marksmanship and Survival builds in [ForeverDB's comparison](https://foreverdb.net/data/builds-compared/hunter.json) (read 31 December 2026, client build 1.60.1.71619) against `forever-sim`, measures the main causes of each change in order, and accounts for every Hunter entry in ForeverDB's [buffs and nerfs](https://foreverdb.net/data/buffs-nerfs.json). The comparison is not a pass mark: nothing in the engine was tuned to it.

## Setup and what the engine leaves out

Each build runs for 250 seconds against one level 62 target, as a level 60 Human Hunter wearing ForeverDB's level 60 gear for its spec from `sim-defaults.json`, with Hunter's Mark on the target (`"debuffs": ["Hunter's Mark"]`) and a Cat pet, except the Lone Wolf build, which runs with no pet. The rotation for each spec follows ForeverDB's `modelled` list for that spec: Beast Mastery keeps Serpent Sting up and casts Bestial Wrath, Rapid Fire, Summon Hawk, Multi-Shot and Arcane Shot; Marksmanship casts Rapid Fire, Aimed Shot, Summon Hawk where the talent is taken, Serpent Sting and Arcane Shot; Survival casts Rapid Fire, Multi-Shot, Serpent Sting, Arcane Shot and Summon Hawk where taken. Every build starts at 12 yards so its shots can fire. The error is the standard error of ten runs of 500 fights, each run seeded upward from its own seed, and builds within three combined standard errors of the difference share a rank. "Never cast" lists rotation spells cast under once in ten fights, counting every rank of the spell.

What `forever-sim` cannot take from ForeverDB's setup, and what that costs:

- **Target:** ForeverDB fights a level 63 boss with 471 armor after Sunder Armor, Faerie Fire and Curse of Recklessness. The compact CLI takes a target at most two levels above the Hunter and has no raid armor debuffs, so these runs use its level 62 target armor.
- **Buffs and consumables:** ForeverDB's builds are fully buffed (Elixir of the Mongoose, Greater Mageblood Elixir, food, Scroll of Agility IV, Leader of the Pack, totems, Trueshot Aura, Mana Spring Totem, Curse of the Elements and Major Mana Potion). The compact CLI has no fields for them, so none of them is in these runs. That is the main reason every result here is about half of ForeverDB's, and it also makes mana talents worth more here, which the Marksmanship section measures.
- **Enchants:** ForeverDB enchants every slot that has one. The compact CLI's gear list takes item IDs only, so no enchants are in these runs.
- **Pet:** ForeverDB uses one generic beast and lists pet family differences as missing. The engine needs a family, so these runs use a Cat. Its Claw and melee are in every pet build's result.
- **Trinket uses and ammunition:** the gear's trinkets give their passive stats only, and arrows add no damage in either sim.

## Level 60 builds

### Beast Mastery

| Build | Talents | Here | ForeverDB | Difference | Rank here | Rank there | Never cast |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Wowhead Raid | `5320001505101251-00530520014` | 238.9 ± 0.1 | 488.27 | -51.1% | 1 | 3 | 14287 |
| ForeverDB | `5520001525101251-0050550001` | 235.4 ± 0.1 | 489.66 | -51.9% | 2 | 2 | 14287 |
| Icy Veins PvE | `5120201505101251-00530520005` | 232.8 ± 0.1 | 491.76 | -52.7% | 3 | 1 | 14287 |
| Wowhead PvP | `5023001505121231-0550050001-4` | 231.6 ± 0.1 | 472.89 | -51.0% | 4 | 4 | 14287 |
| Icy Veins PvP/Leveling | `5120221505101231-3-5050001312` | 209.3 ± 0.1 | 454.51 | -53.9% | 5 | 5 | 14287 |

Arcane Shot (14287) is never cast in any Beast Mastery build here: Summon Hawk is ahead of it and the two share a six second cooldown, so the hawk always wins it. ForeverDB gives Arcane Shot 10.7 DPS in its own Beast Mastery breakdown, so this costs every build here a similar amount and does not move their order.

### Marksmanship

| Build | Talents | Here | ForeverDB | Difference | Rank here | Rank there | Never cast |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Wowhead Raid | `502-0053552501520051-5` | 237.6 ± 0.1 | 487.73 | -51.3% | 1 | 3 | 1293527 |
| Icy Veins Pet PvE | `51202014001-0053052001522051-4` | 223.3 ± 0.1 | 501.89 | -55.5% | 2 | 1 | 14287 |
| ForeverDB | `-0050552401523051-50005003` | 223.3 ± 0.1 | 466.74 | -52.2% | 2 | 5 | 1293527 |
| Icy Veins PvP/Leveling | `51202214001-3051052001522151` | 216.9 ± 0.1 | 483.3 | -55.1% | 4 | 4 | 14287 |
| Icy Veins Lone Wolf | `5-3053552011523051-5` | 202.4 ± 0.1 | 492.79 | -58.9% | 5 | 2 | 1293527 |
| Wowhead PvP | `-0553050511503151-500050001` | 180.4 ± 0.1 | 434.64 | -58.5% | 6 | 6 | 1293527 |

Summon Hawk (1293527) is never cast in the builds that do not take its talent, which is expected. Arcane Shot is never cast in the two pet builds that take Summon Hawk, for the same shared cooldown reason as in Beast Mastery.

### Survival

| Build | Talents | Here | ForeverDB | Difference | Rank here | Rank there | Never cast |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Wowhead Melee Raid | `51202005001-005005-5002302300502201` | 224.0 ± 0.1 | 489.64 | -54.2% | 1 | 1 |  |
| Icy Veins Melee | `53200005021-005003-5002302300500221` | 219.4 ± 0.1 | 471.0 | -53.4% | 2 | 4 |  |
| ForeverDB | `5-00505-500250231050222151` | 216.9 ± 0.1 | 476.59 | -54.5% | 3 | 2 | 1293527 |
| Wowhead PvP | `5023001504101--5022030310512221` | 209.2 ± 0.1 | 462.12 | -54.7% | 4 | 7 |  |
| Icy Veins Ranged-Only | `1-00531500114-52025023020022005` | 193.4 ± 0.1 | 472.07 | -59.0% | 5 | 3 | 1293527 |
| Icy Veins Melee-Weaving Ranged | `-00530501115-50023023005022015` | 191.0 ± 0.2 | 464.39 | -58.9% | 6 | 6 | 1293527 |
| Icy Veins Melee Weaving | `-00531500114-500230230050220151` | 190.9 ± 0.1 | 465.86 | -59.0% | 6 | 5 | 1293527 |
| Wowhead Weaving Raid | `-00530501114-500230230050221051` | 189.3 ± 0.1 | 459.91 | -58.8% | 8 | 8 | 1293527 |

All nineteen builds run with no unsupported talent. No build is refused.

## Why the order differs

ForeverDB's gaps between neighbours are over three combined standard errors for almost every pair above. The reversed pairs below are all of them, and each row is a run at the same setup as the tables (500 fights for each of ten seeds) that restores ForeverDB's order for that pair, or says that no run did. One run can restore several pairs. Where a talent's points had to move for the build to stay legal, they went to Hawk Eye and Improved Concussive Shot, which add no damage at 12 yards.

| ForeverDB's order | What changed in the replay |
| --- | --- |
| Beast Mastery: Icy Veins PvE over ForeverDB | Removing Efficiency from ForeverDB's build drops it from 235.4 to 230.2, below Icy Veins PvE at 232.8. Removing Trueshot Aura instead drops it to 228.5, and removing both to 223.6. |
| Beast Mastery: Icy Veins PvE and ForeverDB over Wowhead Raid | Removing Trueshot Aura from Wowhead Raid drops it from 238.9 to 231.9, below Icy Veins PvE at 232.8. In a one-player run the Hunter's own aura applies to the Hunter. ForeverDB lists the party bonus as missing and checks its recommended build with the talent switched off. |
| Marksmanship: Icy Veins Pet PvE and PvP/Leveling over ForeverDB | Removing Efficiency from ForeverDB's build drops it from 223.3 to 216.7, below the pet build at 223.3 and within three standard errors of PvP/Leveling at 216.9. |
| Marksmanship: Icy Veins Lone Wolf over Wowhead Raid | Giving the Lone Wolf build a Wind Serpent pet, which switches Lone Wolf off, raises it from 202.4 to 239.9, above Wowhead Raid at 237.6. A Cat pet gives 234.9 and a Wolf 224.7, so the pet family's value here is what moves this pair. ForeverDB uses one generic beast and lists family differences as missing. |
| Survival: ForeverDB over Icy Veins Melee | Running ForeverDB's build with MythicSim's melee weaving preset raises it from 216.9 to 268.0, above Icy Veins Melee at 219.4. Removing its Efficiency instead drops it to 210.0. |
| Survival: Icy Veins Ranged-Only over Icy Veins Melee and Wowhead PvP | Giving Ranged-Only a Cat pet, which switches its Lone Wolf off, raises it from 193.4 to 228.0, above Melee at 219.4 and PvP at 209.2. |
| Survival: Icy Veins Melee-Weaving Ranged over Wowhead PvP | Running Melee-Weaving Ranged with the melee weaving preset raises it from 191.0 to 238.1, above Wowhead PvP at 209.2. The same preset raises Icy Veins Melee Weaving from 190.9 to 249.0. |
| Marksmanship: Icy Veins Pet PvE over Wowhead Raid | Open gap. Removing Efficiency from Wowhead Raid gives 231.8, also lowering its Improved Tracking to the pet build's four ranks gives 230.1, also removing Improved Arcane Shot gives 229.8, and also removing Rapid Recuperation gives 228.4, still above the pet build at 223.3. Giving both builds a Wolf pet instead lowers both (211.9 and 227.3) and keeps the gap. No run tried restored this pair. |

Likely untested causes of the remaining gaps, including the open pair above: the raid buffs, enchants and consumables listed in the setup, the level 63 boss armor after raid debuffs, and Sniper Shot, which no rotation above casts and which ForeverDB lists as not simulated yet for Marksmanship. These are named as untested, not as causes.

## Every Hunter entry in ForeverDB's buffs and nerfs

All 67 Hunter entries (37 ability, spell and talent groups) in [buffs-nerfs.json](https://foreverdb.net/data/buffs-nerfs.json), checked against client build 1.60.1.71619 (`simdata.json`). Build suffixes are the last five digits of the entry's client build. **Modelled** means the changed combat behaviour is in the engine. **Already right** means the live client value is what the engine uses, or the change needs no combat mechanic. **Missing** means the engine has no such spell or effect.

| Entry (ID) | Builds | Status | Detail |
| --- | --- | --- | --- |
| Mend Pet (13544) | 71542, 71309 | Missing | No Mend Pet spell in the engine, and Improved Mend Pet registers nothing. The pet takes no ordinary encounter damage, so a pet heal has nothing to act on in these fights. |
| Strider Kick (104981) | 71309, 70425 | Modelled | A normalised main hand swing that shares its cooldown with Aimed Shot and Multi-Shot, with its 30% movement speed aura for three seconds. Movement speed changes no result against a stationary target. |
| Trueshot Aura (105004, 19506, 20905, 20906, 1299348) | 71309, 70790, 70658, 70425, 70170 | Modelled | Registered as a party buff at the live client values. In a one-player run it applies to the Hunter, which the Beast Mastery section measures. |
| Arcane Shot (14287) | 70888, 70790 | Modelled | All eight ranks at the client damage and the 11% of base mana cost. It shares its cooldown with Summon Hawk. |
| Great Stamina (5049) | 70888 | Missing | Pet training is not modelled. A pet here gets its family abilities only, with no trained stamina ranks. |
| Summon Hawk (104966, 1293525, 1293526, 1293527) | 70888 | Modelled | Four ranks at 24, 35, 64 and 81 base damage plus 4% of ranged attack power, two hawks at once for 18 seconds, at the 11% of base mana cost. |
| Aimed Shot (20904) | 70790 | Modelled | All six ranks at the client damage. It shares its cooldown with Multi-Shot. |
| Aspect of the Hawk (25296) | 70790, 70658 | Already right | The live rank values (20 ranged attack power at rank 1 to 120 at rank 7) are the engine's, with the Quick Shots proc where Deadly Aspects is taken. The 70658 rank 1 nerf is not the live value. |
| Serpent Sting (25295) | 70790 | Modelled | All nine ranks at the client damage over 15 seconds. |
| Barrage (105001) | 70790 | Modelled | 5, 10 and 15% on Multi-Shot, Aimed Shot and Volley. |
| Lightning Reflexes (110859) | 70790 | Modelled | Agility multiplier at the live per rank value. |
| Sniper Shot (104997, 1310785, 1310786) | 70790, 70170 | Modelled | The level appropriate rank at the client damage, with a four second cast and a 15 second cooldown. No rotation in the tables casts it. |
| Improved Revive Pet (104972) | 70707 | Already right | A tree move only. The talent registers nothing and there is no Revive Pet spell to improve. |
| Pathfinding (104973) | 70707 | Already right | A tree move and a higher level requirement only. The talent registers nothing and no Aspect of the Cheetah or Pack is modelled. |
| Explosive Trap Effect (14315) | 70658 | Already right | The row the entry removed is the live trap effect at 71619, and the engine uses it for the third Explosive Trap rank. |
| Hunter's Mark (14325) | 70658 | Already right | The live ranks give 15, 35, 60 and 90 ranged attack power, which are the engine's values. The higher tooltip value in this entry is not the live one. |
| Survivalist's Discipline (110860) | 70658 | Modelled | A trap cooldown multiplier at the live value. The proc the entry removes is not the live effect. |
| Dismember (1264972) | 70425 | Modelled | The Crocolisk pet strike at the client damage. Its healing reduction has no effect on a target that is not healed. |
| Mine! (1265064) | 70425 | Modelled | The Owl pet strike at the client damage. Its disarm has no effect on a target with no weapon to lose. |
| Multi-Shot (2643) | 70425 | Modelled | Instant, at the client damage, sharing its cooldown with Aimed Shot. |
| Expose Prey (104985) | 70425, 70291 | Modelled | Melee and ranged attacks on a marked target can open Mongoose Bite for ten seconds. It needs Hunter's Mark on the target, which the tables supply as a debuff. |
| Predator's Edge (110861) | 70425, 70170 | Modelled | Melee ability critical strike damage and off hand weapon damage at the live per rank values. |
| Rapid Recuperation (104999) | 70425 | Modelled | Mana regeneration while casting after Serpent Sting, and more when Rapid Killing is consumed. Nothing dies here, so the Rapid Killing half has nothing to act on. |
| Resourcefulness (104983) | 70425 | Modelled | Trap and melee cost reduction at the live value, with the regeneration proc on ability critical strikes. |
| Aspect of the Beast (1299447) | 70291 | Already right | A wording change only. The engine models the Beast aspect and its Quick Strikes proc where Deadly Aspects is taken. |
| Immolation Trap and Immolation Trap Effect (14301) | 70291 | Modelled | All five trap ranks and their effects at the client damage. The removed effect row is the live fifth rank effect at 71619. |
| Improved Concussive Shot (105012) | 70291 | Missing | The talent registers nothing. Concussive Shot's stun proc is not modelled, and a target here cannot be stunned out of its swing. |
| Improved Wing Clip (104990) | 70291 | Missing | The talent registers nothing. Wing Clip's root proc is not modelled, and targets do not move. |
| Unleashed Fury (104969) | 70291 | Modelled | 3% pet and hawk damage per rank. |
| Tame Beast (1515) | 70245 | Missing | No tame cast. A Hunter's pet here comes from the request's pet family, not from taming. |
| Disengage (14273) | 70170 | Missing | No Disengage cast, so its threat reduction has nothing to act on. |
| Furious Howl (24599) | 70170 | Modelled | The Wolf pet's attack power aura at the live rank values. These runs use a Cat, so it does not appear in the tables. |
| Lacerate (1299332) | 70170 | Missing | A wording change to a bleed the engine has no spell for. |
| Deflection (104995) | 70170 | Modelled | Parry chance at the live per rank value. It changes no result against a target that does not swing at the Hunter. |
| Improved Stings (110870) | 70170 | Modelled | Serpent Sting damage up 6, 13 and 20%, with the Viper Sting and Scorpid Sting halves on spells no rotation here casts. |
| Lacerating Strikes (104984) | 70170 | Modelled | Mongoose Bite also bleeds for 40% of its damage over 21 seconds. It appears only under a weaving rotation. |
