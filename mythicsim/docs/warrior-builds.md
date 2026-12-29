# Whole Warrior builds beside ForeverDB

`fixtures/warrior_builds.py` runs full Arms, Fury and Protection builds through `forever-sim`. This
page keeps its output of 29 December 2026 and explains where the results differ from
[ForeverDB's](https://foreverdb.net/sim/warrior/fury). The comparison is not a pass mark: nothing
in the engine was tuned to it.

```bash
python3 fixtures/warrior_builds.py --bin mythicsim/target/release/forever-sim \
    --engine mythicsim/target/release/forever-engine
```

## Level 60

Every build is one ForeverDB publishes a result for: its own, Icy Veins' and Wowhead's. The gear is
the set on ForeverDB's page for the tree and the rotation is its priority list, held to one stance.
ForeverDB keeps Battle Shout up from the pull. Here the Warrior casts it, pays its 10 Rage and casts
it again as it runs out.
Arms and Fury are damage a second over 250 seconds against a level 62 target; Protection is threat a
second over 180 seconds against a level 62 target that swings for 3,400 to 4,600 every 2 seconds.
The error is the standard error of ten runs of 500 fights, and builds within three errors of the
difference share a rank. "Never cast" means less than one cast in ten fights.

### Arms

| Build | Talents | Here | ForeverDB | Rank here | Rank there | Never cast |
| --- | --- | --- | --- | --- | --- | --- |
| Icy Veins, Wowhead PvE | `30303213132215201-05050005012-1` | 305.5 ± 0.2 | 640.29 | 1 | 1 | 20662 |
| ForeverDB | `30303213032215201-55250000012` | 304.9 ± 0.2 | 640.29 | 1 | 1 | 20662 |
| Wowhead PvP | `03303213132215231-55000105` | 298.4 ± 0.2 | 589.8 | 3 | 3 | 1329555, 20662 |
| Wowhead Leveling | `04323213132215201-05500105` | 297.8 ± 0.1 | 589.8 | 3 | 3 | 1329555, 20662 |

### Fury

| Build | Talents | Here | ForeverDB | Rank here | Rank there | Never cast |
| --- | --- | --- | --- | --- | --- | --- |
| Icy Veins | `30303213102-050530035122100231` | 257.3 ± 0.2 | 744.61 | 1 | 1 | 20662 |
| Wowhead Raid 1 | `30303213002-050530045122100231` | 257.3 ± 0.2 | 744.61 | 1 | 1 | 20662 |
| Wowhead Dungeon | `30303213002-051530055120100231` | 257.3 ± 0.2 | 744.61 | 1 | 1 | 20662 |
| ForeverDB | `3202301-550530055122100231` | 231.3 ± 0.1 | 696.65 | 4 | 4 | 20662 |
| Wowhead Raid 2 | `30303213032-050500250122102231` | 227.7 ± 0.2 | 664.13 | 5 | 5 | 20662 |
| Wowhead PvP | `03303213002-550011350102122231` | 226.2 ± 0.1 | 646.61 | 6 | 6 | 20662 |

### Protection

| Build | Talents | Here | ForeverDB | Rank here | Rank there | Never cast |
| --- | --- | --- | --- | --- | --- | --- |
| Icy Veins Raid | `3-0505000501-050032120331021351` | 995.3 ± 0.7 | 1092.8 | 1 | 2 |  |
| ForeverDB best | `3-0505300201-050032120331021351` | 965.8 ± 0.6 | 1174.66 | 2 | 1 |  |
| Wowhead Dungeon 1 | `04-05050005-050233120301021351` | 958.2 ± 0.6 | 1044.96 | 3 | 4 |  |
| Icy Veins Dungeon | `02-0550010501-050033120301221351` | 955.8 ± 0.5 | 1052.92 | 3 | 3 |  |
| Wowhead Standard | `04-05050005-050530120301021351` | 950.0 ± 0.5 | 1033.14 | 5 | 5 |  |
| ForeverDB | `3500301--250533120330021351` | 910.2 ± 0.3 | 1029.11 | 6 | 6 |  |
| Wowhead Impale | `35301003002-02-050530120301021351` | 909.5 ± 0.4 | 1024.38 | 6 | 7 |  |
| Wowhead Fury-prot | `3-050501350122120031-050230120301` | 738.0 ± 0.5 | 596.64 | 8 | 9 | 23925 |
| Wowhead Dungeon 2 | `353030130020152-05-050033120301` | 723.7 ± 0.4 | 598.76 | 9 | 8 | 23925 |
| Wowhead PvP | `-05050135-0530301230012013` | 615.4 ± 0.3 | 540.19 | 10 | 10 | 23925 |
| Wowhead Dual Wield | `35303013002-050530055120100031` | 490.4 ± 0.3 | 459.3 | 11 | 11 | 23925 |

No build is refused. 20662 is Execute, which needs an execute phase that `forever-sim` doesn't have.
1329555 is Reckless Swings and 23925 Shield Slam, on builds without the talent.

Arms and Fury builds rank as they do on ForeverDB, with its ties. Protection has two swaps between
neighbors and two ties. The near tie at ranks 8 and 9 goes the other way, and Icy Veins' raid build
passes ForeverDB's best, probably because it takes all of Enrage, which ForeverDB's tank model
doesn't have, in place of Furious Precision. The trees themselves change places: Arms is above Fury
here and below it on ForeverDB, which the next section explains.

## What the setup is worth

`forever-sim` has no field for raid buffs, debuffs, enchants, consumables, the player's position, a
level 63 target or an execute phase. This table adds them a row at a time through `forever-engine`,
with 5,000 fights a cell, for ForeverDB's Arms build and Icy Veins' Fury build, the best of each
tree on ForeverDB. The last column is what the Fury build loses without Improved Whirlwind.

| Setup, each row added to the last | Arms | Fury | Improved Whirlwind |
| --- | --- | --- | --- |
| As forever-sim sends it | 304.9 | 257.3 | 4.8% |
| Level 63 boss, raid armor debuffs, length ±10% | 372.1 | 299.6 | 4.9% |
| From behind | 434.8 | 365.9 | 5.2% |
| Execute in the last fifth | 432.0 | 424.4 | 3.3% |
| Totems, Leader of the Pack, elixirs, food | 672.2 | 632.6 | 2.8% |
| Enchants, Mighty Rage Potion | 718.5 | 678.8 | 2.7% |
| ForeverDB's result | 640.29 | 744.61 | 1.05% |

With all of it, Fury reaches 91% of ForeverDB's result and Arms 112%. Fury gains far more than Arms
from Execute, so the missing execute phase explains part of the change of order in `forever-sim`,
but Arms still leads in the last row. What is left:

- **Rage.** ForeverDB uses Classic's formula, 7.5 times a hit's damage over the level's conversion
  value. MythicSim gives a landed white hit a fixed amount by weapon speed, more for a two-hander,
  and doubles it on a critical hit, a rule its notes check against Forever's combat logs, so
  MythicSim's is followed. It favors a slow two-hander and doesn't grow with gear, which fits both
  gaps. How much of them it accounts for isn't measured.
- **Not matched.** The scrolls and Fury's one-handed weapon enchant; the free stance swaps
  ForeverDB assumes (Overpower for Fury, Whirlwind and Recklessness for Arms); and Charge's Rage.
- **Protection.** ForeverDB doubles Shield Slam's damage as threat where MythicSim adds the flat
  threat measured in combat logs, so builds with Shield Slam score lower here and builds without it
  higher. ForeverDB's six raid buffs and its level 63 boss with 2,721 armor are not matched either.

### Improved Whirlwind

An earlier slice found that the talent adds about 6% here and 1.01% on ForeverDB (1.05% in the
file read today). There are two causes:

1. ForeverDB strikes with the main hand only: its
   [Whirlwind](https://foreverdb.net/js/sim/specs/warrior.js) is one `strike` call, whose hand is
   the main hand unless told otherwise. MythicSim strikes with both, and the 30% bonus applies to
   both. In the last row above the main hand is 5.1% of damage and the off hand 4.5%, so the bonus
   is worth 1.2% and 1.1%. That leaves about 0.4% for the shorter cooldown.
2. Whirlwind is a larger share of the damage in `forever-sim`, which has no Execute and no raid
   buffs. That is the difference between 4.8% and 2.7%.

MythicSim's two strikes are followed: the reference engine has them. No combat log was checked.

## Level 40

One synthetic build for each tree, with ForeverDB's level 40 talents and gear. Arms and Fury fight a
level 40 target for 60 seconds, Protection a level 42 one for 120, hit for 670 to 910 every 2 seconds.

| Tree | Talents | Here | ForeverDB | Never cast |
| --- | --- | --- | --- | --- |
| Arms | `30303213032215201` | 168.3 ± 0.4 | 124.5 |  |
| Fury | `-350530005120100231` | 152.4 ± 0.2 | 183.5 |  |
| Protection | `--250430123001001351` | 384.3 ± 0.3 | 334.1 |  |

The rotations follow Icy Veins' levelling guides for
[Arms](https://www.icy-veins.com/wow-forever/arms-warrior-leveling),
[Fury](https://www.icy-veins.com/wow-forever/fury-warrior-leveling) and
[Protection](https://www.icy-veins.com/wow-forever/protection-warrior-leveling), as summarized in
the task; the pages refused an automated read, so the wording was not checked again. Wowhead orders
[Fury's](https://www.wowhead.com/forever/guide/classes/warrior/fury/dps-leveling-tips) differently.

- The guides say "spare Rage" without a number. Heroic Strike waits for 80 Rage (Arms), 70 (Fury)
  and 60 (Protection), Slam for 40, and Reckless Swings for 30 or less. Moving them all by 20 either
  way changes Arms by 1.4%, Fury by 1.6% and Protection by under 1%.
- Left out because the fight has no place for them: Charge, Victory Rush and Execute. Arms leaves
  out Sunder Armor, which the guide keeps for durable targets, and Spearing Strike, which this build
  doesn't take. Fury doesn't wait for two stacks of Gore Drinker.
- **Arms, 35% higher.** The white damage is close (64.9 with nothing cast, 61.4 there), but the Rage
  is not. A 3.5 second two-hander gives 15.75 Rage a hit here at any level, where Classic's formula
  gives about 12 for ForeverDB's average hit. Mortal Strike is cast 7.5 times a fight here, and
  removing it costs 34 damage a second. ForeverDB reports 12.2 for it.
- **Fury, 17% lower.** Execute is 26.6 of ForeverDB's 183.5, and Overpower and Rend, which need
  another stance, are 14.7. Together they are more than the gap.
- **Protection, 15% higher.** The causes weren't separated. Removing Revenge here costs about 101
  threat a second, where ForeverDB reports 48.9 for it, so Revenge is the place to look first.

## Abilities of no talent

| Ability | Status |
| --- | --- |
| Battle Shout 25289 | Rank 7, from a book: 139 attack power. The engine reads it as the trained rank 6, 11551. A Warrior has the buff only when the rotation casts it or the party in a `forever-engine` request supplies it. |
| Demoralizing Shout 11556 | Works. 196 attack power off the target for 45 seconds. |
| Intimidating Shout 5246 | Registered. Nothing to measure: the target can't be feared. |
| Victory Rush 402927 | Registered with no share of attack power, because the client's tooltip shows "?" for it. It is never cast, since nothing dies. |

Improved Cleave (105936), Precision (105929) and Toughness (105973) left the tree on 2 October. They
are in neither ForeverDB's current trees nor this repository's data.

## What the fight can't show

`forever-sim` has no execute phase, so Execute and Improved Execute do nothing. The target has no
weapon to lose, casts nothing, and swings on when stunned, feared or rooted: Improved Disarm,
Improved Shield Bash, Shield Slam's dispel, Spearing Strike's absorb, Concussion Blow, Intimidating
Shout and Improved Hamstring's root. Nothing controls the player: Iron Will. Nobody dies and no
healing is reported: Last Stand, Gore Drinker, Victory Rush. Nothing happens before the pull or
between fights: Charge, Vanguard, Lingering Rage. Nobody has a position: Bloodthirst's movement
speed, and which enemy is closest. A rotation fault can also say nothing, such as an
ability named in the wrong stance; the "never cast" column is there to catch that kind.
