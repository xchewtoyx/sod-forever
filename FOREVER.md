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
* Damage, talents, pets, gear and class rotations retain SoD behavior. Some secondary attacks, pet abilities and threat bonuses still have cap-only data. These are controlled DPS experiments, not predictions of live Forever balance or time to kill. Omit `--preset` for a regular SoD request.
