# Whole Rogue builds beside ForeverDB

`fixtures/rogue_builds.py` runs full Assassination, Combat and Subtlety builds through
`forever-sim`. This page keeps its output of 1 January 2027 and explains where the results
differ from [ForeverDB's](https://foreverdb.net/sim/rogue/combat). The comparison is not a
pass mark: nothing was tuned to it. Run it with
`python3 fixtures/rogue_builds.py --bin mythicsim/target/release/forever-sim`.

## Level 60

Every build is one ForeverDB publishes a result for: Icy Veins' and Wowhead's, from
[builds-compared](https://foreverdb.net/data/builds-compared/rogue.json) (read 1 January
2027); builds two sites publish with the same talents share a row. The gear is the set
ForeverDB publishes for the tree in
[sim-defaults](https://foreverdb.net/data/sim-defaults.json), except that Assassination's
two weapons are daggers here (272843 and 234582 in place of its sword and axe), so
Mutilate itself casts where a build takes it. The rotation is ForeverDB's modelled
priority list for the tree, transcribed in the script, except that Assassination's
builder follows the build: Mutilate for the two builds that take it, Sinister Strike
for the one that does not. The fight is 250 seconds against
a level 62 target from behind; ForeverDB's boss is level 63. The error is the standard
error of ten runs of 500 fights, and builds within three errors of the difference share
a rank. "Never cast" means less than one cast in ten fights.

### Assassination

| Build | Talents | Here | ForeverDB | Rank here | Rank there | Never cast |
| --- | --- | --- | --- | --- | --- | --- |
| Icy Veins, Wowhead PvE | `00530311231251031-32030302020103-001` | 294.6 ± 0.1 | 763.31 | 1 | 1 |  |
| Wowhead PvP 2 | `30520021251301231-3203-0250300011` | 228.5 ± 0.1 | 596.71 | 2 | 2 |  |
| Wowhead PvP 1 | `32501020201-3203002202-023213231020101` | 176.0 ± 0.1 | 514.76 | 3 | 3 |  |

### Combat

| Build | Talents | Here | ForeverDB | Rank here | Rank there | Never cast |
| --- | --- | --- | --- | --- | --- | --- |
| Icy Veins Backstab | `005303002-3203030202012321351-005` | 332.4 ± 0.1 | 720.14 | 1 | 1 |  |
| Wowhead Backstab | `005303002-3203030202012221451-005` | 330.8 ± 0.1 | 719.59 | 2 | 2 |  |
| Icy Veins Sinister Strike | `00530320201-3200132202012321551` | 302.4 ± 0.1 | 639.5 | 3 | 4 |  |
| Icy Veins, Wowhead Venom | `00530320241001-320013220201232115` | 263.5 ± 0.1 | 671.36 | 4 | 3 | 13750 |
| Wowhead PvP | `32501020201-3203002202-023213231020101` | 169.5 ± 0.1 | 515.34 | 5 | 5 | 13750, 13877 |

### Subtlety

| Build | Talents | Here | ForeverDB | Rank here | Rank there | Never cast |
| --- | --- | --- | --- | --- | --- | --- |
| Wowhead PvE 2 | `0053031121135102-02-0052030313210001` | 274.1 ± 0.1 | 782.62 | 1 | 1 | 1325758 |
| Icy Veins Bleed | `00530301-320003-005230231321101151` | 258.3 ± 0.2 | 666.27 | 2 | 3 | 11300 |
| Wowhead PvE 1 | `005320011-320003-035230031321001151` | 247.5 ± 0.2 | 671.6 | 3 | 2 | 11300 |
| Wowhead PvP | `32501020201-3203002202-023213231020101` | 214.1 ± 0.1 | 519.0 | 4 | 4 | 14278, 1325758, 11300, 16511 |

No build is refused. "Never cast" names rotation spells on builds without the talent:
13750 and 13877 (Adrenaline Rush, Blade Flurry) on Combat builds, 1325758 (Death Mark)
on Subtlety PvE 2, 14278 and 16511 (Ghostly Strike, Hemorrhage) on the Subtlety PvP
build, and 11300 (Eviscerate) where Rupture and Death Mark spend the points first.

## Where the two differ

Every build sits far below ForeverDB's number, at about two fifths of it, in the same
proportion for all three trees. ForeverDB's model is fully buffed: poisons on both
weapons (Instant Poison alone is a fifth of its Assassination damage), raid buffs,
totems, consumables, enchants and a level 63 boss. A `forever-sim` request has no field
for any of that, and no way to name a poison, so none of it is in these fights. Nothing
here was tuned to close the gap; the ordering is what the page is for.

Two orderings differ by more than three standard errors, both with a visible cause:

- **Venom Combat (here 4th, there 3rd).** The build's edge on ForeverDB is its poisons:
  Venom's aura raises Poison damage by 30% and its four Vile Poisons points add 16%
  more, on top of the poison damage every build there gets. A `forever-sim` request
  cannot name a poison, so that edge cannot show here at all (the same limit the
  Assassination slice accepted Improved Poisons and Vile Poisons under). With poisons
  absent, the build is a Backstab build without Adrenaline Rush, and it lands behind
  the Sinister Strike build, which has it.
- **Subtlety PvE 1 and Bleed (here 3rd and 2nd, there 2nd and 3rd).** ForeverDB separates
  them by 5.3 DPS (0.8%); here they are 10.8 DPS apart the other way. The builds are
  near-identical in what a fight can show: Bleed takes Improved Slice and Dice 3 and
  PvE 1 does not, and longer Slice and Dice uptime is worth more combo points over 250
  seconds. No rule was changed for it; the two sims resolve a near tie differently.
