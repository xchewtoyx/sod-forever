# Priest builds

## Rank audit before extending the CLI

[ForeverDB class data](https://foreverdb.net/data/classes.json), 1 January 2027.
Values run from rank one to maximum. The first nine talents already have CLI tests on
the base branch. The remaining rows identify what to check before enabling each talent.

| Talent | ForeverDB ranks | Engine on the base branch |
| --- | --- | --- |
| Wand Specialization | 13/25% | No wand attack |
| Spirit Tap | 20/40/60/80/100% | No kill event |
| Improved Shadow Word: Pain | +3/6 s | Matches, one tick per point |
| Improved Mind Blast | -0.5/1/1.5/2/2.5 s | Matches, cooldown modifier |
| Mind Flay | 63 over 3 s | Channel implemented, no movement |
| Improved Mind Flay | 18/35% | Matches, compounds per tick |
| Vampiric Embrace | 10%, double on self, 30 s | Healing debuff implemented |
| Shadow Weaving | 33/67/100%, 3% per stack | Proc and five stacks implemented |
| Shadow Focus | 1/2/3/4/5% | Matches, Shadow hit |
| Blackout | 2/4/6/8/10% | No stun |
| Silence | 5 s, 3 s interrupt | No enemy spellcasts |
| Shadow Reach | 10/20% | Range modifier, fixed target |
| Darkness | 2/4/6/8/10% | Shadow damage modifier |
| Devouring Contagion | -25/50%, spread within 5/10 yards | Cost modifier only, no deaths |
| Shadowform | +10% damage, -50% cost, +100% crit bonus, -15% physical taken | Form aura implements all four |
| Dark Inspiration | 3/6/9/12/15% Spirit for 10 s | Spirit aura |
| Early Demise | 15/30% crit at or below 20% | Execute check on Death |
| Improved Psychic Scream | -2/4 s | No fear |
| Twin Disciplines | 1/2/3/4/5% | Instant spell modifier |
| Silent Resolve | -10/20/30% threat, -5/10/15% control duration | Threat only |
| Mental Strength | 2/4/6/8/10% Intellect | Stat multiplier, comment says 3% per point |
| Meditation | 17/33/50% | Casting regeneration |
| Twilight Focus | 23/47/70% | Pushback resistance |
| Improved Power Word: Shield | 7/14/20% | Healer and prepull absorb modifier |
| Martyrdom | 50/100% | No Focused Casting proc |
| Inner Focus | Free next spell, +25% crit on eligible spells | Activated aura |
| Power in Light | +2/4/6/8/10% Smite and Penance on Holy Fire or SW:P | Matches, dynamic damage taken modifier |
| Holy Precision | +6/12/18% Holy hit | Matches, Holy spell hit modifier |
| Mental Agility | -3/7/10% Smite, Holy Fire, and instant spell cost | Matches, DPS and heal cost modifiers |
| Improved Inner Fire | +15/30/45% Inner Fire armor, +4/8/12 charges | Added armor scaling under Forever rules; charges not tracked |
| Improved Mana Burn | -0.5/1.0 s Mana Burn cast time | No sim effect, Mana Burn not registered |
| Soul Warding | -4 s PW:S cooldown, -60% PW:S cost | Matches (push 115007), Weakened Soul party gating |
| Penance | 3 bolts over 2 s (dmg or heal) | Matches; healer carries bolt class flags under Forever rules |
| Renewed Hope | +2/4/6/8/10% crit, -1/2/3/4/5 s Weakened Soul | Matches, per-member Weakened Soul tracking |
| Divine Aegis | 5/10/15% non-periodic crit heal absorb, cap 20*level | Matches, cap enforced under Forever rules |
| Power Infusion | +20% spell damage and healing, 15 s / 3 min CD | Matches, applies to caster under Forever rules |
| Improved Renew | +5/10/15% Renew | Matches, periodic heal modifier |
| Holy Specialization | +1/2/3/4/5% Holy crit | Matches, DPS and heal crit (including Penance) |
| Spell Warding | -2/4/6/8/10% all spell damage taken | Added across all six magic schools under Forever rules |
| Divine Fury | -0.1/0.2/0.3/0.4/0.5 s Smite, HF, Heal, GH | Matches, cast time modifier |
| Holy Nova | AoE Holy damage + self heal, 0 threat | Matches, zero-threat damage and heal |
| Blessed Recovery | 8/17/25% dmg taken healed over 6 s on crit or >30% hit | Added under Forever rules with rolling carryover |
| Inspiration | +8/17/25% Armor 15 s on non-periodic crit heals | Added under Forever rules (1:1 immediate proc) |
| Holy Reach | +10/20% Smite/HF range, PoH/HN radius | Range modifier only, no distance input |
| Improved Healing | -5/10/15% LH, Heal, GH, Penance, PoM cost | Matches, DPS Penance and heal cost modifiers |
| Searing Light | +2/5% Holy dmg, 5/10% HF tick free Holy Nova | Matches, static Holy damage + immediate proc |
| Holy Binding | Flash Heal echoes 50% healing onto caster, 0 threat | Matches, spell 1328570 echo |
| Litany of Light | 5/10% base mana refund on alternating heal family | Matches, family tracking on cast |
| Spirit of Redemption | 15 s free heals on death | No sim effect, player never dies |
| Spiritual Guidance | 5/10/15/20/25% Spirit to Healing, 1/3/5/6/8% to Damage | Matches, Spirit stat dependencies |
| Spiritual Healing | +3/7/10% healing | Matches across direct heals, Renew, and Penance |
| Prayer of Mending | 5-charge bouncing heal (30 s per jump) | Matches, party damage bounce model |

## Levelling from 10 to 26

Use `"rotation":"levelling"` with at least one talent point and the Shadow or DPS spec.
The wow-forever.gg Priest levelling opener starts with Mind Blast and Shadow Word: Pain.
Devouring Plague joins at 20 and trained Mind Flay fills gaps from 22.
Fortitude uses the engine's level-aware raid buff. Inner Fire uses the class option from
12, using the highest trained rank. A spellbook without Inner Fire grants no armor. The Priest casts Shield on self before combat.
Extra targets share the encounter end time, so Pain needs 18, 21 or 24 seconds left
for all its ticks. Existing level 60 presets stay separate.

## Levels 27 to 44

On packs, use Vampiric Embrace on the primary target from 27 if trained. From 32
the preset uses Shadow Word: Death after the opener in the final fifth only with
`"execute_phase":true`. Omitting the flag or setting it to false leaves the target at full health.
At 42 a trained Shadowform goes up before Shield. These are guide thresholds, separate
from the talent tree's legal point budget. The CLI uses the existing combat model
for the target's health, with time remaining as the estimate of time to live.

## Level 60 comparison

Run `python3 mythicsim/tools/priest_builds.py` from the repository root with the
release CLI built. The five unique Shadow builds, five unique Discipline builds and six
unique Holy builds come from [ForeverDB compared Priest builds](https://foreverdb.net/data/builds-compared/priest.json)
(1 January 2027, client build 71619). Master builds duplicate Icy Veins (Shadow),
Wowhead raid (Discipline) and Wowhead General Raid (Holy).

### Shadow

Each Shadow build uses the same public default gear, enters Shadowform on the first global,
keeps Pain up, casts Plague and Mind Blast on cooldown and fills with Mind Flay.
The fight lasts 250 seconds. The CLI caps the target at 62. ForeverDB uses 63 and
includes wand attacks, Weakness Analyzer, raid buffs, consumables and enchants
missing from this replay. Absolute DPS therefore measures different conditions.

Here the error is the standard error of ten seed means of 500 fights each.
For each pair compare the published gap against three times the quadrature sum
of its published errors. For a separated pair, require the same sign and a gap over
three standard errors of the ten paired differences here. Nothing was tuned.

| Build | Talents | ForeverDB | Here |
| --- | --- | --- | --- |
| Icy Veins | `00530400003-3-50042101251312051` | 674.74 ± 0.235 | 390.47 ± 0.010 |
| Wowhead raid | `00530200103-3-50042201251312051` | 668.88 ± 0.236 | 389.05 ± 0.007 |
| Wowhead dungeon | `00530200003--40542201251312051` | 661.80 ± 0.243 | 389.05 ± 0.007 |
| Wowhead PvP | `00530020033-3-45002221211312051` | 654.20 ± 0.230 | 377.62 ± 0.007 |
| ForeverDB dungeon | `005004--50552201251312251` | 564.24 ± 0.230 | 295.74 ± 0.006 |

After checking Dark Inspiration at the final channel tick, 9 of 10 separated pairs agree. Wowhead raid leads Wowhead dungeon by 7.08 DPS
on ForeverDB (three standard errors of the difference are 1.016). Here they tie.
Every seed returned identical DPS and cast records. The prepared gear gives both
8.6% spell hit before Shadow Focus adds 5% or 4%. Either already covers a level 62
target's 6% miss chance down to the 1% floor. At level 63 the base miss chance
would be 17%, leaving room for that point to matter. The other differences are
Spirit Tap without kills, Twilight Focus without pushback and Inner Focus without
an activation in the published priority. This explains the tie here. The comparison
cannot isolate the exact size of each contribution in ForeverDB.

### Discipline

Discipline and Holy use ForeverDB's published level 60 healer gear over a 180 second fight
with one shared priority: Power Infusion, Inner Focus, Prayer of Mending and Penance on
cooldown (untalented spells skipped), keep Renew up, cast Power Word: Shield whenever a
party member has no Weakened Soul, and fill with Heal. ForeverDB's level 60 healing leaves
out overhealing for a group taking damage and adds raid buffs and a mana potion, while
`forever-sim` heals and shields continuously without pause or raid buffs (with absorbs
counted once under shielding, never double-counted as healing). Nothing was tuned.

| Build | Talents | ForeverDB | Here | Difference |
| --- | --- | --- | --- | --- |
| Wowhead raid | `005005031330011531-0350501303` | 353.36 ± 0.143 | 431.40 ± 0.020 | +22.1% |
| Wowhead dungeon | `025015021330011531-0150510303` | 351.62 ± 0.145 | 407.72 ± 0.027 | +16.0% |
| ForeverDB healing | `005305031330011531-0250500302` | 349.60 ± 0.153 | 426.47 ± 0.018 | +22.0% |
| Icy Veins Mitigation Machine | `005005031330011531-30505103102` | 336.70 ± 0.203 | 423.07 ± 0.025 | +25.7% |
| Wowhead PvP | `0053002013332115-320500330001-05` | 317.77 ± 0.272 | 331.79 ± 0.006 | +4.4% |

No pair is too close to rank on ForeverDB (all 10 pairs exceed 3 SE). The four PvE builds
run +16.0% to +25.7% above ForeverDB because `forever-sim` counts full unclipped
continuous healing and shielding (including Power Infusion's +20% and Renewed Hope's crit
and Weakened Soul reduction, both marked `modelled: false` on ForeverDB); `Wowhead PvP`
skips Power Infusion and Divine Aegis, so its difference is only +4.4%.

8 of 10 separated pairs agree. The two reversals are `Wowhead dungeon` vs `ForeverDB
healing` (`-18.750 ± 0.009` here vs `+2.02` on ForeverDB) and `Wowhead dungeon` vs `Icy
Veins Mitigation Machine` (`-15.351 ± 0.002` here vs `+14.92` on ForeverDB): `Wowhead
dungeon` takes 2/3 Mental Agility and 1/3 Improved Renew (versus 3/3 Mental Agility on
both ForeverDB and Icy Veins), and in an unbuffed continuous-cast fight where Soul Warding
casts Power Word: Shield around 40 times, cheaper instant casts outweigh 1 to 3 ranks of
Improved Healing (which only cheapens Penance and Heal).

### Holy

| Build | Talents | ForeverDB | Here | Difference |
| --- | --- | --- | --- | --- |
| Wowhead General Raid | `00500502133001-33205003030111531` | 357.85 ± 0.131 | 390.01 ± 0.026 | +9.0% |
| Wowhead Throughput Raid | `00500503033001-33500103130111531` | 357.74 ± 0.130 | 405.87 ± 0.010 | +13.5% |
| Icy Veins Full Throttle | `00530300133001-03505103030021531` | 357.27 ± 0.135 | 346.99 ± 0.015 | -2.9% |
| Wowhead dungeon | `005005031330001-0350500303012143` | 357.24 ± 0.129 | 293.45 ± 0.008 | -17.9% |
| ForeverDB healing | `00510503103-03505103030121531` | 346.39 ± 0.158 | 345.24 ± 0.006 | -0.3% |
| Wowhead PvP | `005305201333011331-3020511302` | 341.45 ± 0.171 | 353.24 ± 0.013 | +3.5% |

Pairs too close to rank on ForeverDB (gap within 3 SE): `Wowhead General Raid` vs
`Wowhead Throughput Raid` (`+0.11` vs `0.554`), `Wowhead Throughput Raid` vs `Icy Veins
Full Throttle` (`+0.47` vs `0.562`), `Wowhead Throughput Raid` vs `Wowhead dungeon`
(`+0.50` vs `0.549`), and `Icy Veins Full Throttle` vs `Wowhead dungeon` (`+0.03` vs
`0.560`).

7 of 11 separated pairs agree. The large differences (+9.0% and +13.5% on the two Wowhead
raid builds, -17.9% on `Wowhead dungeon`) and all four separated-pair reversals come from
talents that `forever-sim` models continuously while ForeverDB marks them `modelled:
false` (Prayer of Mending and Power Infusion) plus unbuffed mana pressure:

- `Wowhead dungeon` vs `ForeverDB healing` (`-51.798 ± 0.012` here vs `+10.85` on
  ForeverDB) and `Wowhead dungeon` vs `Wowhead PvP` (`-59.790 ± 0.020` here vs `+15.79`
  on ForeverDB): `Wowhead dungeon` skips both Prayer of Mending and Soul Warding (taking
  Penance instead), whereas `ForeverDB healing` takes Prayer of Mending (5-charge party
  bounce worth over 50 HPS here) and `Wowhead PvP` takes Soul Warding, 3/3 Improved Power
  Word: Shield and Power Infusion. That same gap drives `Wowhead dungeon`'s -17.9% result
  below ForeverDB.
- `Icy Veins Full Throttle` vs `Wowhead PvP` (`-6.247 ± 0.007` here vs `+15.82` on
  ForeverDB) and `ForeverDB healing` vs `Wowhead PvP` (`-7.992 ± 0.012` here vs `+4.94`
  on ForeverDB): `Wowhead PvP` gains from Soul Warding, 3/3 Improved Power Word: Shield
  and Power Infusion (all modelled here without overhealing), while `Icy Veins Full
  Throttle` has 0/3 Mental Agility and 3/5 Mental Strength (going out of mana early
  unbuffed during shield spam) and `ForeverDB healing` has 0/1 Soul Warding and 0/3
  Improved Power Word: Shield.
