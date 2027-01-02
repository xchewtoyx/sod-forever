# Whole Retribution builds beside ForeverDB

`fixtures/paladin_builds.py` runs the level 60 Retribution builds that
[ForeverDB](https://foreverdb.net/sim/paladin/retribution) publishes a result for. This page keeps
its output of 29 December 2026, explains where the results differ, and checks the Paladin abilities
on ForeverDB's list of buffs and nerfs. The comparison is not a pass mark: nothing in the engine was
tuned to it.

```bash
python3 fixtures/paladin_builds.py --engine mythicsim/target/release/forever-engine
```

It uses `forever-engine sim`. The compact `forever-sim` now accepts Holy talents, but Protection
talents outside the existing allowlist are still refused pending the Protection follow-up (PR 2).
`paladin_tests.rs` runs the same six builds in CI.

## Level 60

| Build | Talents | Here | ForeverDB | Difference | Rank here | Rank there | Why | Never cast |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| ForeverDB | `0502521022--05233021201301351` | 691.7 ± 0.6 | 601.14 | +15.1% | 1 | 3 | Windfury Totem and Judgement of the Crusader. Reverence pays for more swaps of seal. ForeverDB leaves Reverence out. |  |
| Icy Veins, Wowhead | `050050002-503-05233011201301351` | 683.0 ± 0.5 | 604.98 | +12.9% | 2 | 1 | Windfury Totem and Judgement of the Crusader. |  |
| Wowhead Retribution | `050050002-503-50233011201301351` | 669.8 ± 0.5 | 604.98 | +10.7% | 3 | 1 | Windfury Totem and Judgement of the Crusader. No Benediction, so mana for fewer swaps of seal. ForeverDB leaves Benediction out. |  |
| Icy Veins Shockadin | `05025210220101--0523301120130135` | 607.5 ± 0.5 | 545.3 | +11.4% | 4 | 4 | Windfury Totem and Judgement of the Crusader. | 20293 |
| Wowhead Shockadin 1 | `05025210221021--0523320120130033` | 602.1 ± 0.5 | 540.7 | +11.4% | 5 | 5 | Windfury Totem and Judgement of the Crusader. | 20293 |
| Wowhead Shockadin 2 | `50025010222101--5023310120130135` | 591.7 ± 0.5 | 530.8 | +11.5% | 6 | 6 | Windfury Totem and Judgement of the Crusader. | 20293 |

The setup is ForeverDB's: its gear, enchants, flask, elixirs, scrolls, food, sharpening stone, raid
buffs and debuffs, 250 seconds, from behind, on a level 63 boss. The rotation is its priority list:
Seal of the Crusader at the pull, Judgement and Holy Strike on cooldown, and Seal of Command, with
one swing under Seal of Righteousness once Unsealed Wrath has stored three Commands. The talents and
results are from its [comparison](https://foreverdb.net/data/builds-compared/paladin.json) of
28 December 2026. The error is the standard error of 5,000 fights, and builds within three errors of
the difference share a rank. "Never cast" means less than one cast in ten fights. The Shockadin
builds never swap to Seal of Righteousness, 20293, because they don't reach Unsealed Wrath. Like
ForeverDB's list, this one doesn't cast Holy Shock.

"Why" names the main causes of the difference first, then what moves a build's rank. In every build
Windfury Totem is worth 104 to 108 DPS here, against 44 of ForeverDB's for its own build, and
Judgement of the Crusader 39 to 48, against nothing (2,000 fights, each taken away alone). The
[next section](#why-the-results-are-higher-here) explains both.

The three Shockadin builds rank as they do there, below the other three. The order of the first
three differs for two reasons, both about mana. The rotation only swaps seals with mana for two more
rounds, and each swap spends three stored Commands.

- **Reverence** lets 30% of mana regeneration go on while casting. That is about 1,200 mana a fight.
  Without its two points ForeverDB's build does 679.5, below Icy Veins' as it is there.
- **Benediction** is five points that Wowhead's Retribution build spends on Deflection. ForeverDB
  gives the two builds the same result.

## Why the results are higher here

This is ForeverDB's own build with each difference taken away in turn. ForeverDB's row is from its
page, 602.1 in all.

| Setup, each row added to the last | DPS | Melee | Seal of Command | Holy Strike | Judgement of Command | Windfury Totem | Seal of Righteousness |
| --- | --- | --- | --- | --- | --- | --- | --- |
| As above | 691.7 | 191.9 | 190.6 | 103.3 | 88.0 | 79.5 | 38.4 |
| No Judgement of the Crusader | 643.9 | 191.9 | 174.6 | 90.2 | 73.6 | 80.4 | 33.2 |
| No Windfury Totem | 539.3 | 191.3 | 154.9 | 90.0 | 73.6 | 0.0 | 29.4 |
| Boss armor 471, not 976 | 555.4 | 207.4 | 154.9 | 90.0 | 73.6 | 0.0 | 29.4 |
| ForeverDB | 602.1 | 215 | 157.1 | 94.1 | 80.7 | 44.4 | 10.7 |

With the first two gone and the boss's armor the same, this sim does 555.4. ForeverDB's result
without its Windfury Totem damage is 557.7. The second row still casts Seal of the Crusader at the pull,
as ForeverDB does, but doesn't judge it.

- **Judgement of the Crusader.** The client's rank 6 adds up to 161 Holy damage. ForeverDB's
  [Retribution module](https://foreverdb.net/js/sim/specs/paladin.js) has amounts for ranks 1 to 4
  only, so at 60 it adds none.
- **Windfury Totem.** ForeverDB rolls it on white swings, at most every 3 seconds, and its extra
  attack sets off no seal. Here Holy Strike and Judgement of Command roll it too, and the attack can
  set off the seal (the hotfixes of 13 November 2026 in [mechanics.md](mechanics.md)).
- **Armor.** ForeverDB takes off both Faerie Fire and Curse of Recklessness, which leaves the boss
  471. In Forever they share one place, so 976 is left.
- **Seal of Righteousness and Judgement of Command.** What is left cancels out. Seal of
  Righteousness can critically strike here and not there, and does more; the judgement does less.
  Neither cause was measured.

## The changed abilities

These are the Paladin entries on ForeverDB's [list](https://foreverdb.net/data/buffs-nerfs.json)
that touch Retribution damage, at the highest rank unless the row says otherwise.
`the_changed_abilities_do_what_foreverdb_lists` in `paladin_tests.rs` holds each number.

| Ability | ForeverDB | Here | Status |
| --- | --- | --- | --- |
| Seal of Righteousness 20293 | 12% of Holy spell power with a slow two-hander, 7.65% with a fast one-hander | 12% with a two-hander, 7.65% with a one-hander, at any speed | Matches |
| Judgement of Righteousness 20286 | 42.9% of spell power, was 50% | 42.9% | Matches |
| Consecration 20924 | 96 over 8 seconds, and 216 more to the first four enemies | 12 a second to everyone and 27 more to the first four, with one, four and five targets | Matches |
| Judgement of the Crusader 20303 | Holy damage taken up by "up to" 161 | 161 times each hit's share of spell power | Matches |
| Retribution Aura 10301 | 20 a hit (rank 1, 7294, is 5, was 7) | 20 a hit (rank 1 is 5) | Matches |

The client sets Seal of Righteousness's share by the hand, not the speed, though ForeverDB's text
runs from one to the other ([mechanics.md](mechanics.md)). No build here uses a one-hander.
