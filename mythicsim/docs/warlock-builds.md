# Whole Warlock builds beside ForeverDB

This page compares the level 60 Affliction, Demonology and Destruction builds in
[ForeverDB's comparison](https://foreverdb.net/data/builds-compared/warlock.json) against
`forever-engine sim`. The spell audit uses client build 1.60.1.71619. The comparison
uses published JSON, not ForeverDB's simulator, and is not a DPS target to tune to.

## Setup and substitutions

All 30 published rows, including masters and duplicates, ran as level 60 Human
Warlocks against one level 63 target (471 armor, 20 yards, 250 seconds). Each row
uses 5,000 fights at seed 1. Gear comes from [sim-defaults.json](https://foreverdb.net/data/sim-defaults.json)
for the spec. Its `modelled` list describes the rotation; `simdata.json` supplies
the slot enchants. The comparison does not give a separate executable rotation,
demon or gear set per talent string.

- Enchants: Arcanum of Rapidity on head and legs, +6 spell power on neck,
  Mystic Rugged Armor Kits on chest and feet, +16 spell power on wrist, +20
  Shadow (Affliction/Demonology) or Fire (Destruction) on hands, +30 spell power
  on main hand, +9 Intellect on off-hand, and Brilliant Wizard Oil.
- Buffs: Flask of Supreme Power, Greater Arcane Elixir, Elixir of Shadow Power,
  Greater Mageblood Elixir, Scroll of Intellect IV, Moonkin Aura, Mana Spring
  Totem, and external Curse of the Elements. Baked Salmon is not available
  directly, so the baseline adds its +28 spell damage via `bonusStats`.
- The baseline uses the Imp described by ForeverDB's damage breakdown, even
  for the recommended Demonology build titled "Succubus". It does not
  infer a different demon or sacrifice from a build name. MythicSim models
  the Imp's mana budget and Demonic Energies; ForeverDB's default assumes
  enough Imp mana.
- Major Mana Potion below 60% mana, Life Tap below 35%, then refresh Bane
  of Agony (Amplify Curse before it if available), Corruption, Siphon Life and
  Immolate when absent. With the corresponding talent, channel Wrack when
  the listed Affliction DoTs are active, cast Shadowburn on cooldown, and
  cast Conflagrate when Immolate is up. Shadow Bolt fills the remaining time.
  The JSON does not specify exact refresh or potion timing. No Incinerate,
  Drain Life, Drain Soul, wand, execute phase or second target was added.
- Weakness Analyzer and Eye of the Beast supply passive stats only; their
  on-use spells are not registered. Robe of the Void and Smolderweb's Eye
  utility is omitted. Forever substitutes trainer ranks for the AQ20 book
  ranks of Shadow Bolt, Corruption and Immolate.

## Level 60 builds

Errors are standard errors. A row's rank is one plus the number of rows ahead
by more than three combined standard errors; duplicate strings were run
separately. This uses the published means and errors, not ForeverDB's
paired-seed build-selection test (also subject to a 0.2% threshold).
Baseline DPS exceeds every published result. The three masters
still rank Affliction, Demonology, Destruction. Taking the best build in
each tree instead, Destruction overtakes Demonology here.

### Affliction

| ID | Build | Talents | Here | ForeverDB | Difference | Rank here / there |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| 0 | Master | `05500020135001351--0050255003` | 770.72 ± 0.23 | 664.33 ± 0.19 | +16.0% | 1 / 1 |
| 1 | Affliction at 60 for dungeons | `25500320135201351--05503` | 765.43 ± 0.24 | 648.93 ± 0.19 | +18.0% | 2 / 2 |
| 2 | Wrack Build | `25500020135201351-0050203001-05` | 756.27 ± 0.23 | 629.93 ± 0.19 | +20.1% | 3 / 3 |
| 3 | Wrack (1 of 2) | `25500020135201351-0050203001-05` | 756.27 ± 0.23 | 629.93 ± 0.19 | +20.1% | 3 / 3 |
| 4 | Progression | `25520123135011351-0050203001` | 756.43 ± 0.24 | 623.36 ± 0.18 | +21.3% | 3 / 5 |
| 5 | SM Ruin (1 of 3) | `2550001013520105--0550305003` | 691.68 ± 0.41 | 590.32 ± 0.21 | +17.2% | 6 / 6 |
| 6 | SM Ruin (2 of 3) | `2550001013520105--0550205103` | 677.08 ± 0.39 | 585.15 ± 0.21 | +15.7% | 8 / 7 |
| 7 | SM/SL | `2252002013421105-0050233201201101` | 573.46 ± 0.21 | 470.11 ± 0.12 | +22.0% | 10 / 10 |
| 8 | SM Ruin (3 of 3) | `2152002013521104--20500551031` | 585.89 ± 0.28 | 537.31 ± 0.16 | +9.0% | 9 / 9 |
| 9 | Wrack (2 of 2) | `00520303131211351-00502-25050001` | 680.74 ± 0.26 | 567.51 ± 0.22 | +20.0% | 7 / 8 |

### Demonology

| ID | Build | Talents | Here | ForeverDB | Difference | Rank here / there |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| 0 | Master | `021-03050032012203013-0550055003` | 642.68 ± 0.38 | 548.34 ± 0.19 | +17.2% | 1 / 1 |
| 1 | Succubus Demonology at 60 | `-0045003231221001351-0550305` | 582.34 ± 0.36 | 491.68 ± 0.19 | +18.4% | 6 / 6 |
| 2 | Demonic Pact Succubus Build | `011-0035003131020301351-0550005003` | 622.09 ± 0.37 | 521.88 ± 0.20 | +19.2% | 4 / 4 |
| 3 | Fire Build | `011-0305003201220301351-0050055003` | 627.64 ± 0.28 | 524.88 ± 0.15 | +19.6% | 2 / 2 |
| 4 | Shadow Build (1 of 2) | `011-0005003231220301351-0550005003` | 622.07 ± 0.37 | 521.88 ± 0.20 | +19.2% | 4 / 4 |
| 5 | Shadow Build (2 of 2) | `011-0305003201220301351-0050055003` | 627.64 ± 0.28 | 524.88 ± 0.15 | +19.6% | 2 / 2 |
| 6 | Demonic Pact/Affliction | `0052030313021-0050233201201131151` | 506.42 ± 0.20 | 412.43 ± 0.11 | +22.8% | 9 / 9 |
| 7 | Demonic Pact/Shadowburn | `0052-0050233201201131351-00550001` | 541.46 ± 0.20 | 449.76 ± 0.11 | +20.4% | 7 / 7 |
| 8 | Tri-spec | `2252000013001-0050203201221231-20530001` | 531.54 ± 0.19 | 442.04 ± 0.11 | +20.2% | 8 / 8 |

### Destruction

| ID | Build | Talents | Here | ForeverDB | Difference | Rank here / there |
| --- | --- | --- | ---: | ---: | ---: | ---: |
| 0 | Master | `25500000032-03-05503551031003` | 571.53 ± 0.32 | 508.29 ± 0.16 | +12.4% | 10 / 1 |
| 1 | Destruction at 60 with Suppression | `05--2551355133121351` | 630.75 ± 0.35 | 463.19 ± 0.15 | +36.2% | 7 / 6 |
| 2 | Demonic Sacrifice Destruction Fire Talent Build | `251-0050203001-0050345103101351` | 638.40 ± 0.31 | 455.03 ± 0.12 | +40.3% | 6 / 8 |
| 3 | Pandemic Destruction DoT Talent Build | `25500000132--0050355103101351` | 684.10 ± 0.32 | 485.97 ± 0.13 | +40.8% | 2 / 2 |
| 4 | Sayaad Build | `2530000013-0004-0050355103101351` | 672.47 ± 0.30 | 477.44 ± 0.13 | +40.8% | 3 / 3 |
| 5 | Imp Build | `2530000013-03020001-0050335103101351` | 699.46 ± 0.31 | 476.79 ± 0.13 | +46.7% | 1 / 4 |
| 6 | Demonic Sacrifice Build (1 of 2) | `205-0050203001-0050355103101351` | 619.73 ± 0.34 | 448.21 ± 0.14 | +38.3% | 8 / 9 |
| 7 | Demonic Sacrifice Build (2 of 2) | `2350000013-0004-0050355103101351` | 663.87 ± 0.32 | 474.40 ± 0.14 | +39.9% | 4 / 5 |
| 8 | SL/Conflagrate | `-1050203201221101-20550551031003` | 497.76 ± 0.27 | 424.79 ± 0.14 | +17.2% | 11 / 10 |
| 9 | Fel Domination/Destruction | `-0050203201201-2050055133101351` | 589.82 ± 0.34 | 420.14 ± 0.14 | +40.4% | 9 / 11 |
| 10 | Curse of Exhaustion/Destruction | `2252000013021--2051055103101351` | 649.41 ± 0.33 | 459.85 ± 0.14 | +41.2% | 5 / 7 |

## What moves DPS and the rankings

Controlled variants use 500 fights at seed 1. The unchanged baseline at the
same sample size is the run that names the AQ20 ranks: Forever remaps all
three IDs, so those runs cast the same spells. These are measurements of
MythicSim, not claims about the unpublished ForeverDB rotation.

| Variant on the recommended build | Affliction | Demonology | Destruction |
| --- | ---: | ---: | ---: |
| Same baseline, AQ20 IDs remapped | 766.10 | 583.71 | 631.83 |
| No Baked Salmon equivalent | 747.55 | 570.42 | 615.91 |
| No Curse of the Elements | 696.45 | 530.64 | 574.39 |
| No demon | 749.45 | 471.80 | 615.81 |
| Succubus instead of Imp | 810.24 | 633.12 | 677.65 |

- **Affliction:** Wrack does 277.4 DPS here vs 217.4 in the published recommended
  breakdown. Bane of Agony is 205.4 vs 157.9 and Corruption 156.8 vs 142.7.
  The baseline never fills with Shadow Bolt on that build; ForeverDB reports
  9.3 DPS from it. Requiring six seconds left on the DoTs before starting
  Wrack drops the recommended build to 730.94; removing Wrack drops it to
  638.68. The six-second rule puts Progression at 651.67, behind both copies of
  the Wrack Build at 690.19 instead of a baseline tie. It also puts Wrack (2
  of 2) at 614.21, below SM Ruin (2 of 3) at 677.42, restoring ForeverDB's
  order. Those results establish sensitivity to the channel rule, not that
  ForeverDB uses that rule.
- **Demonology:** No resolved rank reversal. In the recommended build,
  Shadow Bolt is 266.1 DPS here vs 228.2 there, and Firebolt is 63.3 vs 38.2.
  Removing the demon costs 111.91 DPS, more than its own direct DPS because
  the owner also loses pet-dependent effects. Substituting Succubus raises
  that build by 49.41 DPS.
- **Destruction:** In the recommended build, Shadow Bolt is 196.0 DPS here
  vs 110.0 there, Immolate 102.8 vs 84.3, and Shadowburn 52.4 vs 34.6.
  Conflagrate is 84.5 vs 71.9. The engine applies Shadow and Flame when
  Conflagrate or Shadowburn lands; ForeverDB marks that talent unmodelled
  for this build. Removing it reduces the build from 631.83 to 506.05.

The Destruction reversals below are all pairs where ForeverDB's gap exceeds
three combined standard errors (IDs refer to the Destruction table).

| ForeverDB order | What changed in the replay |
| --- | --- |
| 0 ahead of 1, 2, 3, 4, 5, 6, 7, 9, 10 | Master has no Shadow and Flame. Removing it from the builds named here drops each below Master except 5 (572.28 vs 572.21, indistinguishable at this sample size). |
| 3 and 4 ahead of 5 | Imp Build beats both under the common Imp baseline. Replacing the Imp in all three with a Succubus restores both pairs: 3 at 731.54 and 4 at 723.86 beat 5 at 716.59. Removing Improved Imp from 5 alone drops it from 701.00 to 689.64, still above both unchanged builds. |
| 1 ahead of 2 and 10 | At 500 fights, seed 1, controls for 1/2/10 are 631.83/639.69/649.34 DPS. Lowering Suppression in 1 to two ranks (matching 10) or zero gives 608.86 or 597.54, widening both gaps. Removing the other Affliction points restores both orders: 2 drops to 610.48 and 10 to 579.82. For 1 vs 2, removing Improved Life Tap alone puts 2 at 622.60, below 1. For 1 vs 10, neither Improved Life Tap nor Improved Corruption alone clears three combined standard errors, but removing both puts 10 at 610.39, below 1. The remaining Demonology/Destruction differences do not restore either pair: giving 1 the other builds' trees drops it to 610.48 against 2 or 598.35 against 10; reducing 2's Demonology ranks to match 1 leaves 2 at 638.18. |
| 8 ahead of 9 | Removing Shadow and Flame from 9 drops it from 590.36 to 483.57, below 8 at 498.08. |

Without Shadow and Flame on the Destruction builds, none beats the Demonology
Master (644.45 DPS at the same sample size), restoring the best-build spec order.

Likely untested causes of residual gaps: ForeverDB's precise DoT refresh and
Wrack commitment rules, handling of Improved Shadow Bolt and pet-dependent
buffs, honor of book ranks, and the unregistered trinket uses. The spell
breakdown localizes the differences; it does not identify those untested
mechanics as proven causes.

## Client spell numbers

Compared the engine's Warlock rank ladders with [simdata.json](https://foreverdb.net/data/simdata.json)
for base points, growth, variance, spell coefficient and tick period on numeric effects.
The audit matched 114 rank rows and three additional Hellfire triggers. The count includes
the curse and armor ladders, Firestone and Spellstone triggers, and the hand-entered
Firebolt and Lash of Pain ranks. The published data does not include Demonic
Brand's damage proc rows (1293697 and 1293698), but its level 60 tooltip gives
65 to 68. The engine matches that base range; the coefficient and lower-level
scaling could not be verified. The audit found no reason to change the engine.

| Spell | Client 71619 and engine behavior |
| --- | --- |
| Drain Life | Base ticks are 12/17/26/34/43/51, with 0.1 spell power per tick. The first five are already overlaid by the 11 December hotfix. |
| Shadow Bolt | All ten rows agree, including rank 10's 268 base and 0.857 coefficient. Forever prepares trainer rank 9 (251 base, same coefficient) at 60; asking for 25307 is remapped to 11661, not a damage correction. |
| Bane of Agony | Six base tick rows: 6/10/14/21/33/46, with 0.133 spell power and 2-second cadence; the engine applies the escalating tick weights. |
| Wrack | Its own base damage is 25.2 + 1.75 per level above 40, floored to 60 at 60, plus 0.2002 spell power per tick. Its separate rate effect doubles the cadence of Corruption, Siphon Life and Bane of Agony while channeling. |
| Curse of Recklessness | All four rows lower armor by 175/285/395/505. The engine uses the armor effect, with no attack power buff; it does not model fear prevention. |
| Curse of the Elements | All four rows agree: -30/-45/-60/-75 magic resistance and 4/6/8/10% increased magic damage taken. The level 60 request uses the rank 4 raid debuff. |
| Demon Skin | Client ranks grant 40/120 armor and 3/5 in-combat health regeneration. No engine spell. |
| Demon Armor | All five rows agree on 210/300/390/480/570 armor and 3/6/9/12/15 Shadow resistance. The engine applies those, but not the client's 7/9/11/13/15 in-combat health regeneration. |

## Every Warlock entry in ForeverDB's buffs and nerfs

All 34 Warlock entries in [buffs-nerfs.json](https://foreverdb.net/data/buffs-nerfs.json),
grouped only where the same answer applies. Build suffixes identify the individual
entries. **Already right** includes quiet data or tooltip changes that need no
new combat mechanic. **Modelled** means the changed combat behavior is present;
partial coverage is spelled out.

| Entry | Build suffixes | Status | Reason |
| --- | --- | --- | --- |
| Health Funnel | 71542, 71309 | Missing | No channeled pet heal. Demons take no ordinary encounter damage. |
| Wrack | 71542, 70888, 70790, 70170 | Modelled | The live channel, damage and DoT rate supersede the original 36-point debuff and interim 0.286 coefficient. |
| Drain Life | 71346 | Modelled | Dedicated lower-rank hotfix, with rank 6 unchanged. |
| Fear | 71346, 71091, 70790 | Missing | No Fear cast or enemy movement response. |
| Create Healthstone | 71309 | Missing | No conjure cast; an existing Major Healthstone is supported as a separate healing item, not damage. |
| Soul Siphon | 70888 | Modelled | Counts the three named DoTs for Drain Life and Wrack. Missing Drain Soul itself. |
| Shadow and Flame | 70790 | Modelled | School buffs and Immolate preservation; no shard inventory for the Shadowburn refund. |
| Improved Drains | 70707 | Modelled | Live bonus for Drain Life, not Wrack. Missing Drain Soul and Drain Mana. |
| Bane of Agony | 70658, 70532 | Already right | Quiet edits; live damage rows and escalating ticks are used. |
| Amplify Curse | 70532, 70425 | Modelled | +50% Bane of Agony; Curse of Weakness and Curse of Exhaustion are missing. |
| Fel Concentration | 70532 | Missing | Channels cannot lose casting time to hits. |
| Intensity | 70532 | Missing | No pushback on Warlock hardcasts or channels. |
| Curse of Recklessness | 70425, 70291 | Already right | Latest armor values, no extra attack power; no fear prevention. |
| Demon Armor | 70425 | Already right | Changed armor aura type, same applied armor and resistance. Health regeneration remains missing. |
| Demon Skin | 70425 | Missing | No cast or pre-pull armor option. |
| Portal of Summoning | 70425 | Missing | No summon-other-player cast; its new mana cost and cooldown are irrelevant for a stationary DPS fight. |
| Demonic Embrace | 70425 | Already right | Stamina scaling matches 3/6/9/12/15%. |
| Destructive Reach | 70425 | Modelled | 10/20% range with explicit distance; no AoE radius bonus. |
| Grim Reach | 70425 | Missing | No 10/20% Affliction range; the old periodic-damage effect is not applied. |
| Shadow Mastery | 70425 | Modelled | Live 2/4/6/8/10% Shadow bonus. |
| Soul Link | 70425 | Already right | Rank is available at its talent tier. The engine approximates transfer as owner damage reduction. |
| Shadow Bolt | 70291 | Already right | Live rank rows, including the changed lower ranks. |
| Demonic Brand | 70291 | Modelled | Searing Pain threat reduction plus demon charges, with Fire or high-threat Shadow for the respective demon. |
| Curse of the Elements | 70170 | Already right | All magic schools and the client rank values. |
| Soul Harvest | 70170 | Missing | No Drain Soul or qualifying target deaths for the regeneration proc. |
