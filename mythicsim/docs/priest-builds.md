# Shadow Priest builds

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
| Improved Power Word: Shield | 7/14/20% | Healer absorb modifier only |
| Martyrdom | 50/100% | No Focused Casting proc |
| Inner Focus | Free next spell, +25% crit on eligible spells | Activated aura |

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
