# Headless levelling

From a disposable checkout with Go 1.21.13, Make and protoc 3.21.12, put `$(go env GOPATH)/bin` on PATH. Item generation may rewrite tracked files.

```sh
go install google.golang.org/protobuf/cmd/protoc-gen-go@v1.33.0
make sim/core/proto/api.pb.go binary_dist/dist.go && make items
GOFLAGS=-tags=with_db go test ./sim/... ./cmd/wowsimcli/...
go build --tags=with_db -o wowsimcli ./cmd/wowsimcli/cli_main.go
echo '{"raid":{"parties":[{"players":[{"class":"ClassMage","race":"RaceHuman","level":20,"mage":{"options":{}},"rotation":{"type":"TypeAPL","priorityList":[{"action":{"castSpell":{"spellId":{"spellId":3140}}}}]}}]}]},"simOptions":{"iterations":100,"randomSeed":42}}' > mage.json
./wowsimcli sim --preset levelling --infile mage.json --outfile result.json
```

Check `error`, then read `raidMetrics.dps.avg`. One standard error is `raidMetrics.dps.stdev` divided by the square root of the iteration count.

## Preset assumptions

* `levelling` replaces the encounter with one same-level target for 30 seconds. `levelling+2` adds two target levels. Both remove allied dummies, use frontal combat and clear supplied raid, party and individual buffs, debuffs and consumes. Class effects and automatic attacks remain active.
* Assume a normal, stationary target with no innate school resistance or incoming swings. The existing attack table and partial resist calculations use the actual level gap. Armor comes from class 1 of `creature_template_classlevelstats`.
* [ClassicDB 1.12.1 z2815](https://github.com/cmangos/classic-db/blob/1324a15657c2c49120c1d8309a9bd6a952de0cb9/Full_DB/ClassicDB_1_12_1_z2815.sql.gz) supplies armor, `player_classlevelstats.basehp` and `player_levelstats`. Subtract the simulator's race offsets from Dwarf rows, using Orc for Shaman, Undead for Mage and Warlock, and Night Elf for Druid. This avoids double-counting racial bonuses.
* Keep SoD rows at 25/40/50/60, including health differences for Mage, Priest, Hunter and Shaman. Other levels use `assets/db_inputs/basestats` mana and melee/spell crit columns (crit × 100). Dodge and attack power follow the existing class formulas.
* Spell configs specify learn levels. For legacy player actions without them, the fallback uses ClassicDB `spell_template.SpellLevel` for ranked class IDs above 10 referenced in class code. Levelling requires explicit levels and exact spell IDs. Regular requests preserve omitted-level behavior. Saved level-40/50 Bloodthirst rotations using 23894 resolve casts and cooldowns to 23881/23892 only outside these presets.
* [ForeverDB trainer levels](https://foreverdb.net/spells) gate two SoD rune equivalents in these presets, Priest Shadow Word Death (401955 at 32) and Mage Frostfire Bolt (401502 at 40). Only active equipment and enabled swaps are checked. Other runes are rejected because [client presence alone does not establish an unlock](https://foreverdb.net/help/classes-and-races).
* Damage, pets, gear and class rotations still use many SoD mechanics. Some secondary attacks, pet abilities and threat bonuses still have cap-only data. These are controlled DPS experiments, not predictions of live Forever balance or time to kill. Omit `--preset` to use the supplied encounter.

## Forever talent builds

This fork targets the headless CLI. Browser presets can fail validation. For example, the Phase 7 Fire Mage default spends points in unsupported talents. The browser has no diagnostic opt-in and does not migrate saved settings or shared links. Treat old exports as SoD data even when their digits fit the new trees.

Use the Forever tree order for every request. Old SoD point strings are positional and cannot safely be reused. Each digit is the rank of one talent in row and column order. Separate trees with a hyphen and omit trailing zeroes. The simulator checks ranks and field mappings. It does not check whether a character could spend the points at that level or whether a build meets every prerequisite.

The digits alone cannot identify their source. For example, Paladin `01` meant Divine Intellect in SoD. In Forever it means Divine Strength. Convert one point in Divine Intellect by name to get `-1`. The `sim` and `bulk` commands print the Forever interpretation of allocated points to stderr. Check those names before using results. The `decodelink` command only decodes the original export.

Bulk requests validate the base build before generating gear combinations. A rejected `bulk` command exits with an error and writes no rankings. With explicit opt-in, keep the `unmodelledTalents` diagnostic from stderr alongside the CSV. Use the default non-verbose mode for CSV on stdout.

Convert a target file with `./wowsimcli talents target.json`, or pipe JSON to the same command.

```sh
echo '{"class":"Mage","slots":[{"slot":"A","target":[{"tree":"Arcane","talent":"Missile Barrage","id":105809,"ranks":1},{"tree":"Frost","talent":"Improved Frostbolt","ranks":5}]}]}' | ./wowsimcli talents
```

```json
[{"slot":"A","talentsString":"0000001--05","unmodelledTalents":["Missile Barrage"]}]
```

Copy the selected `talentsString` into the player in a raid request. The converter looks up each talent by ForeverDB talent ID within the class and falls back to its name if the ID is missing or unknown. It rejects duplicate talents, unknown names without a matching ID, and ranks outside the talent's range.

By default, points in a talent marked **not modelled** return an error naming the talent before any iterations run. Set `"allowUnmodelled": true` at the top of a raid or stat weights request to run a diagnostic anyway. Bulk runs use the flag in `baseSettings`. Read `unmodelledTalents` on the result. A listed talent may have a partial SoD effect or none at all. Do not rank builds or draw balance conclusions from those results. The migrated regression fixtures opt in to exercise the retained code paths.

### Regeneration

Run `python3 tools/forever_talents.py` with Python 3.10 or newer to fetch [ForeverDB classes.json](https://foreverdb.net/data/classes.json). To replay a saved response, run the following commands from the repository root.

```sh
python3 tools/forever_talents.py --source classes.json
python3 -B tools/check_forever_talents.py classes.json 847a496c3219bff01dc4f3d115362f58642497dc
make sim/core/proto/api.pb.go ui/core/proto/api.ts
GOFLAGS=-tags=with_db go test -run Forever -v ./sim/core ./cmd/wowsimcli/cmd
```

The checker needs the pre-migration commit in local Git history. It compares the layouts and prerequisites with the response and checks surviving names, field numbers, new numbers and reservations against that revision.

The generator matches rank spell IDs first, then normalized names. For example, Shaman Lightning Mastery now uses the spell ID of the former Elemental Mastery, so its field stays `elemental_mastery`. The UI and Go simulator share the generated JSON. All raw `pre` tuples are in `prerequisites`, including rank and any third value. The picker draws the first prerequisite. ForeverDB lists Bestial Swiftness and Bestial Wrath for Hunter Intimidation, while Bestial Wrath itself requires Intimidation. Using the first edge avoids a cycle.

Surviving fields keep their wire numbers. Six fields switch between a single point (`bool`) and multiple ranks (`int32`). Both use varints, but clients must regenerate types and must not interpret old point strings as Forever builds. Retired talent gates for Aimed Shot, Consecration and Omen of Clarity now use the trainer levels. Other class mechanics retain their existing approximations.

### Support inventory

The table includes every talent so that value changes are covered even when ForeverDB keeps the same spell ID and omits the new flag. **Modelled** indicates a reviewed implementation for the simulated effect. **No sim effect** covers utility outside the stationary encounter, including movement, crowd control and pushback protection. That is the Go sim's view: in the Rust engine a target that swings pushes a Druid's casts back, so Nature's Focus counts, and Frost Nova deals damage on its cooldown, so Improved Frost Nova does too. **Not modelled** includes changed values, missing mechanics and effects whose parity has not been established. Review the ID allowlists in the generator against the rank descriptions whenever the source changes. Unlisted IDs default to not modelled.

For the Rust `forever-sim` CLI, all 53 Mage talents (18 Arcane, 17 Fire, 18 Frost) are accepted;
see [mechanics](mythicsim/docs/mechanics.md) and [Mage builds](mythicsim/docs/mage-builds.md).
Thirty-five are modelled in full (including Improved Frost Nova's cooldown on its damage). The
other 18 depend on missing mechanics or inputs in whole or in part:
- Arcane: Wand Specialization (no wand attacks), Improved Channeling (no Mage pushback),
  Magic Absorption (resistances only; no mana refund on full resist), Arcane Geometry (no range
  checks), Arcane Shielding (Mage Armor only; no Mana Shield), Improved Counterspell (no
  Counterspell or silence).
- Fire: Flame Throwing (no starting distance input in the compact CLI), Impact (no stun),
  Burning Soul (Fire threat only; no Mage pushback), Improved Fire Ward (no Fire Ward),
  Blast Wave (damage only; no daze).
- Frost: Frost Warding (Ice Armor and Ice Barrier only; no Frost Ward), Frostbite (target cannot
  be frozen), Permafrost (slow holds nothing), Improved Blizzard (Fingers of Frost chill only; no
  slow), Arctic Reach (no range or radius checks), Ice Block (not cast), Shatter (Fingers of Frost
  only; target cannot be frozen).

The Rust `forever-sim` CLI accepts all 52 Warlock talents (17 Affliction, 19 Demonology,
16 Destruction) in the Go inventory below. Every Warlock ID in the table is in Rust's
[`SUPPORTED`](mythicsim/src/bin/forever_sim/talents.rs), regardless of its Go support label.
Acceptance is not full simulation: see [Warlock mechanics](mythicsim/docs/mechanics.md#warlock-abilities-on-client-160171619)
and the [whole-build comparison](mythicsim/docs/warlock-builds.md) for the missing effects.
The [Go simulator](sim/warlock/talents.go#L262-L278) models Master Summoner's cast time
and mana cost reductions and has [Fel Domination](sim/warlock/fel_domination.go) for its
summoning casts. The Rust simulator has no summoning casts.

The Rust `forever-sim` CLI accepts all 16 Hunter Beast Mastery talents in tiers 1 to 7
and all 16 Hunter Marksmanship talents and 18 Survival talents in tiers 1 to 7.
Set `"pet": "Cat"` (or another supported family, such as Wind Serpent or Wolf) at level 10
or higher to start with a tamed pet. Omit `pet` for no pet. Compact pets start active and
use a two-second base swing. This is an unverified assumption across families, not a
per-family value. It remains to be checked in the level-60 build comparison.
Deadly Aspects adds the Quick Shots and Quick Strikes procs. Endurance Training adds pet
health, not armor. Focused Fire increases Hunter and pet damage while the pet is active,
and Unleashed Fury increases pet damage. Ferocity adds pet and hawk crit, Summon Hawk
shares Arcane Shot's cooldown, and Bestial Discipline adds pet focus and Hunter casting
mana regeneration. Intimidation, Frenzy and Bestial Wrath buff the tamed pet.
Improved Aspect of the Monkey, Improved Revive Pet, Pathfinding and Bestial Swiftness
are accepted but have no sim effect: the affected spells or movement bonuses are not
modelled. Improved Mend Pet and Spirit Bond are also accepted without a combat effect;
see [Hunter Beast Mastery](mythicsim/docs/mechanics.md#hunter-beast-mastery-tiers-4-to-7).
Marksmanship adds Hawk Eye's range, Lethal Attacks' crit, Improved Stings' Serpent Sting
damage, Efficiency's mana savings, Careful Aim's attack power, shorter cooldowns from
Rapid Killing and Improved Arcane Shot, and Lone Wolf's damage without an active pet.
Improved Concussive Shot is accepted without effect. See
[Hunter Marksmanship](mythicsim/docs/mechanics.md#hunter-marksmanship-tiers-1-to-3)
for the parts that one-player fights do not model.
Trueshot Aura adds ranged attack power, Mortal Shots increases ranged critical damage,
and Rapid Recuperation lets mana regenerate while casting after Serpent Sting lands.
Barrage and Ranged Weapon Specialization increase shot damage. Scatter Shot and Sniper Shot
can be used in a custom rotation. See [Marksmanship tiers 4 to 7](mythicsim/docs/mechanics.md#hunter-marksmanship-tiers-4-to-7)
for details and omitted effects.
Survival adds Improved Tracking's damage to trackable targets, Savage Strikes' melee
ability crit, Survivalist's health, Clever Traps' damage and Surefooted's hit. Deflection,
Entrapment, Improved Wing Clip and Deterrence are accepted without effect in supported
fights. See [Survival tiers 1 to 3](mythicsim/docs/mechanics.md#hunter-survival-tiers-1-to-3)
for details and omitted effects.
Later Survival talents improve trap hit and cooldowns, melee critical damage and off-hand
damage, mana costs and casting regeneration, and Agility. Strider Kick adds a melee strike
and a movement speed burst. Set `"debuffs": ["Hunter's Mark"]` to start with the target
marked. With Expose Prey, landed ranged or melee attacks can open Mongoose Bite, which
bleeds with Lacerating Strikes. Counterattack has no effect in supported fights. See
[Survival tiers 4 to 7](mythicsim/docs/mechanics.md#hunter-survival-tiers-4-to-7).
Unchecked Hunter talents are still refused. The generated table below records Go support
separately.

<!-- generated by tools/forever_talents.py -->

### Warrior

| Tree | Talent | ID | New | Support |
| --- | --- | --- | --- | --- |
| Arms | Improved Heroic Strike | 105958 |  | modelled |
| Arms | Deflection | 105957 |  | modelled |
| Arms | Improved Rend | 105956 |  | not modelled |
| Arms | Improved Charge | 105955 |  | not modelled |
| Arms | Improved Tactical Mastery | 105954 |  | not modelled |
| Arms | Improved Overpower | 105952 |  | modelled |
| Arms | Anger Management | 105951 |  | modelled |
| Arms | Deep Wounds | 105950 |  | not modelled |
| Arms | Spearing Strike | 105949 | yes | not modelled |
| Arms | Two-Handed Weapon Specialization | 105948 |  | not modelled |
| Arms | Impale | 105947 |  | modelled |
| Arms | Bloodthrill | 110524 | yes | not modelled |
| Arms | Sweeping Strikes | 105945 |  | not modelled |
| Arms | Weaponmaster | 105944 | yes | not modelled |
| Arms | Improved Slam | 110858 |  | not modelled |
| Arms | Improved Hamstring | 105942 |  | no sim effect |
| Arms | Mortal Strike | 105941 |  | not modelled |
| Fury | Booming Voice | 105938 |  | not modelled |
| Fury | Cruelty | 105939 |  | modelled |
| Fury | Lingering Rage | 110857 | yes | no sim effect |
| Fury | Unbridled Wrath | 105937 |  | not modelled |
| Fury | Furious Precision | 105953 | yes | not modelled |
| Fury | Piercing Howl | 105935 |  | no sim effect |
| Fury | Blood Craze | 105934 |  | not modelled |
| Fury | Enrage | 105931 |  | not modelled |
| Fury | Dual Wield Specialization | 105933 |  | not modelled |
| Fury | Reckless Swings | 113636 | yes | not modelled |
| Fury | Improved Execute | 105932 |  | not modelled |
| Fury | Improved Berserker Rage | 105978 |  | not modelled |
| Fury | Death Wish | 105927 |  | not modelled |
| Fury | Gore Drinker | 113569 | yes | not modelled |
| Fury | Improved Intercept | 105926 |  | not modelled |
| Fury | Improved Whirlwind | 105977 | yes | not modelled |
| Fury | Flurry | 105928 |  | not modelled |
| Fury | Bloodthirst | 105930 |  | not modelled |
| Protection | Improved Bloodrage | 105974 |  | not modelled |
| Protection | Shield Specialization | 105976 |  | not modelled |
| Protection | Iron Will | 113570 |  | no sim effect |
| Protection | Anticipation | 105975 |  | not modelled |
| Protection | Improved Revenge | 105969 |  | not modelled |
| Protection | Improved Thunder Clap | 105972 |  | not modelled |
| Protection | Last Stand | 105970 |  | modelled |
| Protection | Master of Defense | 105971 | yes | not modelled |
| Protection | Improved Disarm | 105967 |  | no sim effect |
| Protection | Defiance | 110856 |  | not modelled |
| Protection | Improved Sunder Armor | 105968 |  | not modelled |
| Protection | Vanguard | 105966 | yes | not modelled |
| Protection | Improved Shield Bash | 105963 |  | no sim effect |
| Protection | Improved Shield Wall | 105964 |  | not modelled |
| Protection | Concussion Blow | 105965 |  | no sim effect |
| Protection | Focused Rage | 105961 |  | not modelled |
| Protection | Bastion | 105962 |  | not modelled |
| Protection | Shield Slam | 105959 |  | not modelled |

### Paladin

| Tree | Talent | ID | New | Support |
| --- | --- | --- | --- | --- |
| Holy | Spiritual Focus | 105335 |  | no sim effect |
| Holy | Divine Strength | 113630 |  | modelled |
| Holy | Healing Light | 105333 |  | not modelled |
| Holy | Reverence | 110871 | yes | not modelled |
| Holy | Improved Seals | 105334 |  | not modelled |
| Holy | Purifying Power | 105327 |  | not modelled |
| Holy | Divine Favor | 105325 |  | not modelled |
| Holy | Illumination | 105329 |  | not modelled |
| Holy | Holy Conduit | 105704 | yes | not modelled |
| Holy | Divine Precision | 105324 | yes | not modelled |
| Holy | Infusion of Light | 110873 |  | not modelled |
| Holy | Oath of Light | 105330 | yes | not modelled |
| Holy | Consecrated Ground | 110872 | yes | not modelled |
| Holy | Holy Shock | 105323 | yes | not modelled |
| Holy | Boundless Light | 113631 | yes | not modelled |
| Holy | Holy Power | 105321 |  | not modelled |
| Holy | Light's Vigil | 105320 | yes | not modelled |
| Protection | Divine Intellect | 105332 |  | modelled |
| Protection | Redoubt | 105626 |  | not modelled |
| Protection | Precision | 105638 |  | modelled |
| Protection | Guardian's Favor | 105637 |  | no sim effect |
| Protection | Sacred Duty | 105632 | yes | not modelled |
| Protection | Templar's Bulwark | 105625 | yes | not modelled |
| Protection | Improved Hammer of Justice | 105633 |  | no sim effect |
| Protection | Shield Specialization | 110874 |  | not modelled |
| Protection | Toughness | 105630 |  | modelled |
| Protection | Swift Judgement | 110878 | yes | not modelled |
| Protection | Improved Righteous Fury | 105634 |  | not modelled |
| Protection | Anticipation | 105636 |  | not modelled |
| Protection | Stoicism | 105639 | yes | not modelled |
| Protection | Holy Shield | 105628 |  | not modelled |
| Protection | Reckoning | 105627 |  | not modelled |
| Protection | Iron Creed | 110879 | yes | not modelled |
| Protection | Shieldsworn | 110875 | yes | not modelled |
| Retribution | Deflection | 105707 |  | modelled |
| Retribution | Benediction | 105706 |  | not modelled |
| Retribution | Improved Judgement | 105705 |  | modelled |
| Retribution | Conviction | 105703 |  | not modelled |
| Retribution | Sanctified Judgement | 105701 | yes | not modelled |
| Retribution | Vindication | 105702 |  | not modelled |
| Retribution | Unyielding Faith | 105331 |  | no sim effect |
| Retribution | Seal of Command | 105696 |  | not modelled |
| Retribution | Pursuit of Justice | 105699 |  | no sim effect |
| Retribution | Eye for an Eye | 105698 |  | not modelled |
| Retribution | Sacred Arbiter | 105700 | yes | not modelled |
| Retribution | Two-Handed Weapon Specialization | 105697 |  | not modelled |
| Retribution | Turn Evil | 113629 | yes | not modelled |
| Retribution | Repentance | 105694 |  | no sim effect |
| Retribution | Vengeance | 105693 |  | not modelled |
| Retribution | Champion of the Light | 110882 | yes | not modelled |
| Retribution | Unsealed Wrath | 105692 | yes | not modelled |

### Hunter

| Tree | Talent | ID | New | Support |
| --- | --- | --- | --- | --- |
| Beast Mastery | Deadly Aspects | 104960 |  | not modelled |
| Beast Mastery | Endurance Training | 104976 |  | not modelled |
| Beast Mastery | Focused Fire | 104975 | yes | not modelled |
| Beast Mastery | Improved Aspect of the Monkey | 104974 |  | not modelled |
| Beast Mastery | Improved Revive Pet | 104972 |  | not modelled |
| Beast Mastery | Pathfinding | 104973 |  | no sim effect |
| Beast Mastery | Bestial Swiftness | 104970 |  | no sim effect |
| Beast Mastery | Unleashed Fury | 104969 |  | not modelled |
| Beast Mastery | Improved Mend Pet | 104968 |  | not modelled |
| Beast Mastery | Ferocity | 104967 |  | not modelled |
| Beast Mastery | Summon Hawk | 104966 | yes | not modelled |
| Beast Mastery | Spirit Bond | 104965 |  | not modelled |
| Beast Mastery | Intimidation | 104964 |  | not modelled |
| Beast Mastery | Bestial Discipline | 104963 |  | not modelled |
| Beast Mastery | Frenzy | 104962 |  | modelled |
| Beast Mastery | Bestial Wrath | 104961 |  | modelled |
| Marksmanship | Hawk Eye | 105013 |  | no sim effect |
| Marksmanship | Improved Concussive Shot | 105012 |  | no sim effect |
| Marksmanship | Lethal Attacks | 105011 |  | not modelled |
| Marksmanship | Improved Stings | 110870 | yes | not modelled |
| Marksmanship | Efficiency | 105009 |  | not modelled |
| Marksmanship | Careful Aim | 105008 | yes | not modelled |
| Marksmanship | Rapid Killing | 105005 |  | not modelled |
| Marksmanship | Improved Arcane Shot | 105006 |  | not modelled |
| Marksmanship | Lone Wolf | 105007 |  | not modelled |
| Marksmanship | Trueshot Aura | 105004 | yes | not modelled |
| Marksmanship | Mortal Shots | 105002 |  | not modelled |
| Marksmanship | Rapid Recuperation | 104999 | yes | not modelled |
| Marksmanship | Barrage | 105001 |  | not modelled |
| Marksmanship | Scatter Shot | 105000 |  | not modelled |
| Marksmanship | Ranged Weapon Specialization | 104998 |  | not modelled |
| Marksmanship | Sniper Shot | 104997 | yes | not modelled |
| Survival | Improved Tracking | 104996 |  | not modelled |
| Survival | Deflection | 104995 |  | not modelled |
| Survival | Entrapment | 104994 |  | no sim effect |
| Survival | Savage Strikes | 104993 |  | not modelled |
| Survival | Survivalist | 104992 |  | modelled |
| Survival | Improved Wing Clip | 104990 |  | no sim effect |
| Survival | Clever Traps | 104991 |  | not modelled |
| Survival | Surefooted | 104987 |  | not modelled |
| Survival | Deterrence | 104986 |  | not modelled |
| Survival | Survival Tactics | 104988 |  | not modelled |
| Survival | Predator's Edge | 110861 | yes | not modelled |
| Survival | Counterattack | 104989 |  | not modelled |
| Survival | Resourcefulness | 104983 |  | not modelled |
| Survival | Expose Prey | 104985 | yes | not modelled |
| Survival | Survivalist's Discipline | 110860 | yes | not modelled |
| Survival | Strider Kick | 104981 | yes | not modelled |
| Survival | Lightning Reflexes | 110859 |  | not modelled |
| Survival | Lacerating Strikes | 104984 | yes | not modelled |

### Rogue

| Tree | Talent | ID | New | Support |
| --- | --- | --- | --- | --- |
| Assassination | Improved Gouge | 105742 |  | no sim effect |
| Assassination | Remorseless Attacks | 105723 |  | not modelled |
| Assassination | Malice | 105722 |  | not modelled |
| Assassination | Ruthlessness | 105721 |  | modelled |
| Assassination | Improved Expose Armor | 105717 |  | not modelled |
| Assassination | Improved Slice and Dice | 105739 |  | modelled |
| Assassination | Vigor | 105720 |  | not modelled |
| Assassination | Blood Splatter | 105718 | yes | not modelled |
| Assassination | Lethality | 105716 |  | not modelled |
| Assassination | Vile Poisons | 105714 |  | not modelled |
| Assassination | Cold Blood | 105715 |  | not modelled |
| Assassination | Improved Poisons | 105713 |  | not modelled |
| Assassination | Relentless Strikes | 113633 |  | not modelled |
| Assassination | Venom | 105712 | yes | not modelled |
| Assassination | Improved Kidney Shot | 105711 |  | not modelled |
| Assassination | Seal Fate | 105710 |  | not modelled |
| Assassination | Mutilate | 105709 |  | not modelled |
| Combat | Coup de Grace | 105708 |  | not modelled |
| Combat | Efficient Strikes | 105741 |  | not modelled |
| Combat | Lightning Reflexes | 113398 |  | not modelled |
| Combat | Puncturing Wounds | 105719 | yes | not modelled |
| Combat | Deflection | 105738 |  | not modelled |
| Combat | Precision | 105737 |  | modelled |
| Combat | Improved Sprint | 105732 |  | no sim effect |
| Combat | Endurance | 105736 |  | not modelled |
| Combat | Riposte | 105735 |  | not modelled |
| Combat | Composure | 105759 | yes | not modelled |
| Combat | Improved Kick | 105733 |  | no sim effect |
| Combat | Flawless Execution | 108100 | yes | not modelled |
| Combat | Weapon Expertise | 105726 |  | not modelled |
| Combat | Aggression | 105730 |  | not modelled |
| Combat | Dual Wield Specialization | 113635 |  | not modelled |
| Combat | Blade Flurry | 105728 |  | not modelled |
| Combat | Hack and Slash | 105727 |  | not modelled |
| Combat | Flash of Steel | 105740 | yes | not modelled |
| Combat | Adrenaline Rush | 105724 |  | modelled |
| Subtlety | Setup | 105751 |  | not modelled |
| Subtlety | Master of Deception | 105761 |  | no sim effect |
| Subtlety | Opportunity | 105760 |  | not modelled |
| Subtlety | Dirty Deeds | 105745 |  | not modelled |
| Subtlety | Camouflage | 105756 |  | no sim effect |
| Subtlety | Improved Ambush | 105749 |  | not modelled |
| Subtlety | Dirty Tricks | 105757 | yes | no sim effect |
| Subtlety | Initiative | 105755 |  | not modelled |
| Subtlety | Premeditation | 105743 |  | not modelled |
| Subtlety | Serrated Blades | 105752 |  | not modelled |
| Subtlety | Elusiveness | 105753 |  | not modelled |
| Subtlety | Ghostly Strike | 105754 |  | not modelled |
| Subtlety | Quick Getaway | 110867 | yes | no sim effect |
| Subtlety | Heightened Senses | 105747 |  | not modelled |
| Subtlety | Preparation | 105746 |  | not modelled |
| Subtlety | Hemorrhage | 105748 |  | not modelled |
| Subtlety | Boot Knife | 105750 | yes | not modelled |
| Subtlety | Death Mark | 110866 | yes | not modelled |

### Priest

| Tree | Talent | ID | New | Support |
| --- | --- | --- | --- | --- |
| Discipline | Power in Light | 110853 | yes | not modelled |
| Discipline | Wand Specialization | 105850 |  | not modelled |
| Discipline | Twin Disciplines | 105849 | yes | not modelled |
| Discipline | Silent Resolve | 105848 |  | not modelled |
| Discipline | Holy Precision | 110852 | yes | not modelled |
| Discipline | Mental Strength | 105837 |  | modelled |
| Discipline | Martyrdom | 105845 |  | no sim effect |
| Discipline | Mental Agility | 105842 |  | not modelled |
| Discipline | Inner Focus | 105844 |  | not modelled |
| Discipline | Improved Power Word: Shield | 105846 |  | not modelled |
| Discipline | Meditation | 105843 |  | modelled |
| Discipline | Improved Inner Fire | 105841 |  | not modelled |
| Discipline | Improved Mana Burn | 105838 |  | not modelled |
| Discipline | Soul Warding | 105839 |  | not modelled |
| Discipline | Penance | 105834 |  | not modelled |
| Discipline | Renewed Hope | 105835 |  | not modelled |
| Discipline | Divine Aegis | 105840 |  | not modelled |
| Discipline | Power Infusion | 105836 |  | not modelled |
| Holy | Twilight Focus | 105867 |  | no sim effect |
| Holy | Improved Renew | 105866 |  | not modelled |
| Holy | Holy Specialization | 110855 |  | not modelled |
| Holy | Spell Warding | 105864 |  | modelled |
| Holy | Divine Fury | 105863 |  | not modelled |
| Holy | Holy Nova | 105862 |  | not modelled |
| Holy | Blessed Recovery | 105861 |  | not modelled |
| Holy | Inspiration | 105860 |  | not modelled |
| Holy | Holy Reach | 105859 |  | no sim effect |
| Holy | Improved Healing | 105858 |  | not modelled |
| Holy | Searing Light | 105857 |  | not modelled |
| Holy | Holy Binding | 105856 | yes | not modelled |
| Holy | Litany of Light | 105855 | yes | not modelled |
| Holy | Spirit of Redemption | 105854 |  | not modelled |
| Holy | Spiritual Guidance | 105853 |  | not modelled |
| Holy | Spiritual Healing | 105852 |  | not modelled |
| Holy | Prayer of Mending | 105851 |  | not modelled |
| Shadow | Shadow Focus | 110851 |  | not modelled |
| Shadow | Blackout | 105832 |  | no sim effect |
| Shadow | Spirit Tap | 105833 |  | not modelled |
| Shadow | Improved Mind Blast | 105831 |  | modelled |
| Shadow | Improved Shadow Word: Pain | 105830 |  | modelled |
| Shadow | Shadow Reach | 105829 |  | no sim effect |
| Shadow | Improved Psychic Scream | 105828 |  | no sim effect |
| Shadow | Mind Flay | 105826 |  | not modelled |
| Shadow | Improved Mind Flay | 105825 | yes | not modelled |
| Shadow | Dark Inspiration | 105823 | yes | not modelled |
| Shadow | Vampiric Embrace | 105820 |  | not modelled |
| Shadow | Shadow Weaving | 105821 |  | not modelled |
| Shadow | Silence | 105824 |  | no sim effect |
| Shadow | Devouring Contagion | 105819 | yes | not modelled |
| Shadow | Early Demise | 110854 | yes | not modelled |
| Shadow | Darkness | 105818 |  | modelled |
| Shadow | Shadowform | 105817 |  | not modelled |

### Shaman

| Tree | Talent | ID | New | Support |
| --- | --- | --- | --- | --- |
| Elemental | Convection | 104773 |  | not modelled |
| Elemental | Concussion | 104772 |  | not modelled |
| Elemental | Elemental Devastation | 104769 |  | not modelled |
| Elemental | Reverberation | 104767 |  | modelled |
| Elemental | Elemental Alacrity | 104771 |  | not modelled |
| Elemental | Call of Flame | 104770 |  | not modelled |
| Elemental | Elemental Focus | 104768 |  | not modelled |
| Elemental | Elemental Warding | 104765 |  | not modelled |
| Elemental | Trial by Fire | 104764 |  | not modelled |
| Elemental | Eye of the Storm | 104763 |  | no sim effect |
| Elemental | Earthbound | 104762 | yes | no sim effect |
| Elemental | Elemental Reach | 104761 |  | no sim effect |
| Elemental | Call of Thunder | 104760 |  | not modelled |
| Elemental | Lightning Overload | 104759 |  | not modelled |
| Elemental | Elemental Fury | 104766 |  | not modelled |
| Elemental | Lightning Mastery | 104758 |  | not modelled |
| Enhancement | Earth's Grasp | 104757 |  | no sim effect |
| Enhancement | Thundering Strikes | 104753 |  | not modelled |
| Enhancement | Ancestral Knowledge | 104756 |  | not modelled |
| Enhancement | Guardian Totems | 104754 |  | not modelled |
| Enhancement | Mental Dexterity | 104755 |  | not modelled |
| Enhancement | Improved Lightning Shield | 104751 |  | not modelled |
| Enhancement | Elemental Weapons | 104750 |  | not modelled |
| Enhancement | Shamanistic Focus | 104749 | yes | not modelled |
| Enhancement | Anticipation | 104748 |  | not modelled |
| Enhancement | Toughness | 104746 |  | not modelled |
| Enhancement | Flurry | 104747 |  | not modelled |
| Enhancement | Stormstrike | 104743 |  | not modelled |
| Enhancement | Improved Ghost Wolf | 104752 |  | no sim effect |
| Enhancement | Spirit Weapons | 104745 |  | not modelled |
| Enhancement | Mental Quickness | 104744 |  | not modelled |
| Enhancement | Improved Stormstrike | 104742 | yes | not modelled |
| Enhancement | Maelstrom Weapon | 104741 |  | not modelled |
| Enhancement | Rage of the Farseer | 104740 |  | not modelled |
| Restoration | Improved Healing Wave | 104739 |  | not modelled |
| Restoration | Tidal Focus | 104729 |  | not modelled |
| Restoration | Mindfulness | 104734 | yes | not modelled |
| Restoration | Natural Grace | 104736 |  | not modelled |
| Restoration | Totemic Focus | 104735 |  | modelled |
| Restoration | Improved Reincarnation | 104737 |  | not modelled |
| Restoration | Ancestral Healing | 104731 |  | not modelled |
| Restoration | Healing Focus | 104733 |  | no sim effect |
| Restoration | Water Shield | 104732 |  | not modelled |
| Restoration | Tidal Mastery | 104738 |  | not modelled |
| Restoration | Restorative Totems | 104730 |  | not modelled |
| Restoration | Mana Tide Totem | 104728 |  | not modelled |
| Restoration | Healing Way | 104727 |  | not modelled |
| Restoration | Nature's Swiftness | 104726 |  | not modelled |
| Restoration | Purification | 104725 |  | not modelled |
| Restoration | Riptide | 104724 |  | not modelled |

### Mage

| Tree | Talent | ID | New | Support |
| --- | --- | --- | --- | --- |
| Arcane | Wand Specialization | 105815 |  | not modelled |
| Arcane | Improved Channeling | 105813 |  | no sim effect |
| Arcane | Arcane Resilience | 105802 |  | not modelled |
| Arcane | Arcane Subtlety | 105812 |  | not modelled |
| Arcane | Magic Absorption | 105811 |  | not modelled |
| Arcane | Arcane Concentration | 105810 |  | modelled |
| Arcane | Missile Barrage | 105809 |  | not modelled |
| Arcane | Arcane Geometry | 105808 |  | no sim effect |
| Arcane | Arcane Impact | 105807 |  | not modelled |
| Arcane | Arcane Blast | 105806 |  | not modelled |
| Arcane | Arcane Shielding | 105805 |  | not modelled |
| Arcane | Improved Counterspell | 105804 |  | no sim effect |
| Arcane | Arcane Meditation | 105803 |  | not modelled |
| Arcane | Arcane Wrath | 113627 | yes | not modelled |
| Arcane | Presence of Mind | 105801 |  | modelled |
| Arcane | Arcane Mind | 105800 |  | not modelled |
| Arcane | Arcane Instability | 105799 |  | modelled |
| Arcane | Arcane Power | 105798 |  | modelled |
| Fire | Incineration | 105796 |  | not modelled |
| Fire | Accelerant | 105795 |  | not modelled |
| Fire | Ignite | 105794 |  | modelled |
| Fire | Flame Throwing | 105793 |  | no sim effect |
| Fire | Impact | 105792 |  | no sim effect |
| Fire | Burning Soul | 105789 |  | not modelled |
| Fire | Improved Flamestrike | 105791 |  | modelled |
| Fire | Pyroblast | 105790 |  | not modelled |
| Fire | Improved Fire Blast | 105797 |  | not modelled |
| Fire | Improved Scorch | 105788 |  | not modelled |
| Fire | Improved Fire Ward | 105787 |  | not modelled |
| Fire | Heating Up | 105786 |  | not modelled |
| Fire | Master of Elements | 105785 |  | not modelled |
| Fire | Critical Mass | 105784 |  | modelled |
| Fire | Blast Wave | 105783 |  | not modelled |
| Fire | Fire Power | 105782 |  | not modelled |
| Fire | Combustion | 105781 |  | not modelled |
| Frost | Frost Warding | 105780 |  | not modelled |
| Frost | Improved Frostbolt | 105779 |  | modelled |
| Frost | Precision | 105778 |  | modelled |
| Frost | Ice Shards | 105777 |  | modelled |
| Frost | Frostbite | 105774 |  | not modelled |
| Frost | Improved Frost Nova | 105775 |  | no sim effect |
| Frost | Permafrost | 105776 |  | not modelled |
| Frost | Frost Channeling | 105772 |  | not modelled |
| Frost | Improved Blizzard | 105771 |  | not modelled |
| Frost | Ice Lance | 105767 | yes | not modelled |
| Frost | Arctic Reach | 105770 |  | no sim effect |
| Frost | Ice Block | 105769 |  | not modelled |
| Frost | Shatter | 105768 |  | not modelled |
| Frost | Improved Cone of Cold | 105765 |  | not modelled |
| Frost | Cold Snap | 105766 |  | not modelled |
| Frost | Fingers of Frost | 105764 |  | not modelled |
| Frost | Winter's Chill | 105763 |  | not modelled |
| Frost | Ice Barrier | 105762 |  | not modelled |

### Warlock

| Tree | Talent | ID | New | Support |
| --- | --- | --- | --- | --- |
| Affliction | Improved Life Tap | 105921 |  | not modelled |
| Affliction | Suppression | 105925 |  | not modelled |
| Affliction | Improved Corruption | 105924 |  | modelled |
| Affliction | Grim Reach | 105923 |  | no sim effect |
| Affliction | Soul Harvest | 105922 |  | not modelled |
| Affliction | Improved Drains | 105920 |  | not modelled |
| Affliction | Improved Bane of Agony | 105919 |  | not modelled |
| Affliction | Fel Concentration | 105918 |  | no sim effect |
| Affliction | Amplify Curse | 105916 |  | not modelled |
| Affliction | Pandemic | 105917 |  | not modelled |
| Affliction | Malevolence | 110876 | yes | not modelled |
| Affliction | Nightfall | 105914 |  | not modelled |
| Affliction | Curse of Exhaustion | 105913 |  | no sim effect |
| Affliction | Siphon Life | 105912 |  | not modelled |
| Affliction | Soul Siphon | 105911 |  | not modelled |
| Affliction | Shadow Mastery | 105910 |  | not modelled |
| Affliction | Wrack | 105909 | yes | not modelled |
| Demonology | Improved Health Funnel | 105905 |  | not modelled |
| Demonology | Improved Imp | 105908 |  | not modelled |
| Demonology | Demonic Embrace | 105907 |  | not modelled |
| Demonology | Unholy Power | 105906 |  | not modelled |
| Demonology | Demonic Aegis | 105902 | yes | not modelled |
| Demonology | Improved Voidwalker | 105904 |  | not modelled |
| Demonology | Fel Vitality | 105903 |  | not modelled |
| Demonology | Demonic Energies | 105899 | yes | not modelled |
| Demonology | Improved Sayaad | 105901 |  | not modelled |
| Demonology | Demonic Sacrifice | 105900 |  | not modelled |
| Demonology | Master Summoner | 105898 |  | modelled |
| Demonology | Decimation | 105897 |  | not modelled |
| Demonology | Fel Domination | 105895 |  | modelled |
| Demonology | Demonic Brand | 105896 | yes | not modelled |
| Demonology | Improved Felhunter | 105894 | yes | not modelled |
| Demonology | Soul Link | 105892 |  | not modelled |
| Demonology | Demonic Knowledge | 105893 |  | not modelled |
| Demonology | Master Demonologist | 105891 |  | not modelled |
| Demonology | Demonic Pact | 105890 |  | not modelled |
| Destruction | Destructive Reach | 105881 |  | no sim effect |
| Destruction | Improved Shadow Bolt | 105889 |  | not modelled |
| Destruction | Bane | 105888 |  | not modelled |
| Destruction | Molten Skin | 105885 | yes | not modelled |
| Destruction | Cataclysm | 105887 |  | not modelled |
| Destruction | Aftermath | 105886 |  | not modelled |
| Destruction | Ruin | 105883 |  | not modelled |
| Destruction | Shadowburn | 105884 |  | not modelled |
| Destruction | Intensity | 105882 |  | no sim effect |
| Destruction | Agonizing Flames | 105879 |  | not modelled |
| Destruction | Conflagrate | 105880 | yes | not modelled |
| Destruction | Pyroclasm | 105878 |  | no sim effect |
| Destruction | Bane of Havoc | 105876 | yes | not modelled |
| Destruction | Fire and Brimstone | 105877 | yes | not modelled |
| Destruction | Shadow and Flame | 105875 |  | not modelled |
| Destruction | Incinerate | 105874 |  | not modelled |

### Druid

| Tree | Talent | ID | New | Support |
| --- | --- | --- | --- | --- |
| Balance | Starlight Wrath | 104923 |  | not modelled |
| Balance | Genesis | 104924 | yes | not modelled |
| Balance | Moonglow | 104925 |  | not modelled |
| Balance | Moon and Stars | 104931 |  | not modelled |
| Balance | Nature's Majesty | 104927 | yes | not modelled |
| Balance | Nature's Reach | 104929 |  | not modelled |
| Balance | Improved Entangling Roots | 104926 |  | not modelled |
| Balance | Nature's Splendor | 104928 | yes | not modelled |
| Balance | Insect Swarm | 104930 |  | not modelled |
| Balance | Vengeance | 104932 |  | not modelled |
| Balance | Improved Starfire | 104933 |  | not modelled |
| Balance | Overgrowth | 110844 |  | no sim effect |
| Balance | Nature's Grace | 104934 |  | not modelled |
| Balance | Eclipse | 104935 |  | not modelled |
| Balance | Dreamstate | 104936 |  | not modelled |
| Balance | Moonkin Form | 104937 |  | not modelled |
| Feral Combat | Ferocity | 104938 |  | not modelled |
| Feral Combat | Furor | 104939 |  | not modelled |
| Feral Combat | Feral Swiftness | 104943 |  | not modelled |
| Feral Combat | Feral Instinct | 104940 |  | not modelled |
| Feral Combat | Brutal Impact | 104941 |  | no sim effect |
| Feral Combat | Thick Hide | 104942 |  | not modelled |
| Feral Combat | Shredding Attacks | 104945 |  | not modelled |
| Feral Combat | Savage Fury | 104948 |  | not modelled |
| Feral Combat | Feral Charge | 104944 | yes | no sim effect |
| Feral Combat | Sharpened Claws | 104946 |  | not modelled |
| Feral Combat | Predatory Strikes | 104952 |  | not modelled |
| Feral Combat | Lacerate | 104949 | yes | not modelled |
| Feral Combat | Predatory Discipline | 104951 | yes | not modelled |
| Feral Combat | Blood Frenzy | 104947 |  | not modelled |
| Feral Combat | Leader of the Pack | 104955 |  | not modelled |
| Feral Combat | Natural Instinct | 104950 | yes | not modelled |
| Feral Combat | Rend and Tear | 104953 | yes | not modelled |
| Feral Combat | Natural Reaction | 104954 |  | not modelled |
| Feral Combat | Primal Bite | 104956 |  | not modelled |
| Feral Combat | Shifting Power | 113563 | yes | not modelled |
| Restoration | Nature's Focus | 104957 |  | no sim effect |
| Restoration | Heart of the Wild | 104958 |  | not modelled |
| Restoration | Naturalist | 104922 |  | not modelled |
| Restoration | Reflection | 104920 |  | not modelled |
| Restoration | Natural Shapeshifter | 104919 |  | modelled |
| Restoration | Subtlety | 104917 |  | not modelled |
| Restoration | Gift of Nature | 104916 |  | not modelled |
| Restoration | Bloom | 104918 | yes | not modelled |
| Restoration | Tranquil Spirit | 104915 |  | not modelled |
| Restoration | Improved Rejuvenation | 104914 |  | not modelled |
| Restoration | Swiftmend | 104912 |  | not modelled |
| Restoration | Nature's Swiftness | 104921 |  | not modelled |
| Restoration | Living Spirit | 104911 | yes | not modelled |
| Restoration | Improved Tranquility | 104909 |  | not modelled |
| Restoration | Improved Regrowth | 104913 |  | not modelled |
| Restoration | Wild Growth | 104910 |  | not modelled |
