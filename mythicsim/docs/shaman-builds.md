# Shaman builds

## Rank audit before extending the CLI

[ForeverDB class data](https://foreverdb.net/data/classes.json), 1 January 2027.
Values run from rank one to maximum. The twelve talents through level 26 already have
CLI tests on the base branch. The remaining rows identify what to check across the
three slices.

| Tree | Talent | ForeverDB ranks | Engine on the base branch |
| --- | --- | --- | --- |
| Elemental | Convection | -2/4/6/8/10% Shock, LB, CL mana | Matches, static cost mod |
| Elemental | Concussion | +1/2/3/4/5% LB, CL, ES damage | Matches, static damage mod |
| Elemental | Elemental Devastation | +3/6/9% melee crit for 10 s on spell crit | Matches, delayed proc aura |
| Elemental | Reverberation | -0.2/0.4/0.6/0.8/1.0 s Shock CD | Matches, static cooldown mod |
| Elemental | Elemental Alacrity | -0.17/0.33/0.50 s LB, CL cast | Matches, static cast mod |
| Elemental | Call of Flame | +5/10/15% Fire Totem, FS, FN; +3/6/9 s FS | Matches, damage and tick mods |
| Elemental | Elemental Focus | 10% Clearcasting (-100% next damage spell) | Matches, proc aura |
| Elemental | Elemental Warding | -3/7/10% Fire, Frost, Nature damage taken | Matches, school taken multiplier |
| Elemental | Trial by Fire | +10/20% FN, -2/4 s FN CD, +10/20 s Magma | Talent matches; Fire Nova export hardcodes rank 5 (408428) below 52 |
| Elemental | Eye of the Storm | 23/47/70% LB, CL pushback resist | No Shaman pushback modelled |
| Elemental | Earthbound | Earthbind Totem roots 5 s | No Earthbind Totem or movement |
| Elemental | Elemental Reach | +3/6 yd LB, CL, FN range | Range mod on LB, CL, FS; no distance input in compact CLI |
| Elemental | Call of Thunder | +5% LB, CL crit; -50% LB, CL mana | Matches under Forever rules (slot `lava_burst`) |
| Elemental | Lightning Overload | 10/20/30% half-damage free zero-threat copy | Matches under Forever rules (hotfix curve) |
| Elemental | Elemental Fury | +20/40/60/80/100% crit damage bonus | Matches, static crit multiplier |
| Elemental | Lightning Mastery | -0.5 s LB cast, 0 s CL CD for 15 s (2 m CD) | Matches under Forever rules (slot `elemental_mastery`) |
| Enhancement | Earth's Grasp | +25/50% Stoneclaw HP, +10/20% Earthbind radius | Neither totem modelled |
| Enhancement | Thundering Strikes | +1/2/3/4/5% all crit | Matches, static crit mod |
| Enhancement | Ancestral Knowledge | +2/4/6/8/10% Intellect | Matches, stat multiplier |
| Enhancement | Guardian Totems | +10/20% Stoneskin/Windwall, -1/2 s Grounding | None of those totems modelled |
| Enhancement | Mental Dexterity | 33/66/100% Intellect to AP | Matches under Forever rules |
| Enhancement | Improved Lightning Shield | +5/10/15% Lightning Shield orb damage | Matches, static damage mod on orb |
| Enhancement | Elemental Weapons | +7/13/20% RB, +13/27/40% WF, +5/10/15% FT/FB | Matches, imbue modifiers |
| Enhancement | Shamanistic Focus | -45% Shock, Lightning Shield mana | Matches, static cost mod |
| Enhancement | Anticipation | +2/4/6% Dodge | Matches, Dodge rating |
| Enhancement | Toughness | +2/4/6/8/10% Stamina | Matches, Stamina multiplier |
| Enhancement | Flurry | +6/12/18/24/30% attack speed for 3 swings | Matches under Forever rules (hotfix curve) |
| Enhancement | Stormstrike | 100% weapon dmg, +20% next LB/CL/ES (8 s CD) | Matches, talent ladder |
| Enhancement | Improved Ghost Wolf | -1/3 s Ghost Wolf cast, indoors | Ghost Wolf not modelled |
| Enhancement | Spirit Weapons | Parry, -30% threat (+30% with Rockbiter) | Matches, parry and threat multipliers |
| Enhancement | Mental Quickness | 15/30% Intellect to spell damage and healing | Matches, spell damage dependency |
| Enhancement | Improved Stormstrike | 50/100% chance for 50% casting regen and dodge/parry reset | Matches, proc and reset auras |
| Enhancement | Maelstrom Weapon | +1/3/5/7/9% spell hit; 6/7/8/9/10 PPM, -20% LB cast/cost, +3/6/9/12/15% dmg/stack | Matches under Forever rules |
| Enhancement | Rage of the Farseer | +30% attack speed for 25 s (3 m CD) | Matches, major cooldown |
| Restoration | Tidal Focus | -2/4/6/8/10% heal mana, +1/2/3/4/5% hit | Matches, hit and heal cost |
| Restoration | Mindfulness | 17/33/50% casting mana regen | Matches, casting regen |
| Restoration | Natural Grace | -5/10/15% spell threat | Matches, spell threat mod |
| Restoration | Totemic Focus | -5/10/15/20/25% totem mana | Matches, totem cost mod |
| Restoration | Improved Reincarnation | -10/20 m CD, +2/4% max health, +10/20% revive | Health multiplier only; sheet calibration below 60 needs check |
| Restoration | Ancestral Healing | +8/17/25% target armor on heal crit | Heal-only buff; out of scope for damage sims |
| Restoration | Healing Focus | 23/47/70% heal pushback resist | Heal-only pushback; no sim effect |
| Restoration | Water Shield | 3 globes, 2% max mana on spell crit or hit taken (3.5 s ICD) | Matches under Forever rules |
| Restoration | Tidal Mastery | +1/2/3/4/5% heal crit | Heal crit (and non-critting shield orb); no damage effect |
| Restoration | Mana Tide Totem | 110/166/246/363 mana per 3 s for 12 s (5 m CD) | Matches under Forever rules (party buff driver) |
| Restoration | Healing Way | +8/17/25% Healing Wave | Heal-only; out of scope for damage sims |
| Restoration | Nature's Swiftness | Next Nature cast instant (3 m CD) | Matches under Forever rules |
| Restoration | Riptide | 445 HoT over 15 s, +50% Chain Heal | Restoration heal only; out of scope for damage sims |

Improved Healing Wave, Restorative Totems and Purification are not spent by any
compared Elemental or Enhancement build and remain refused by `forever-sim`.

## Elemental and Enhancement builds at 30 and 40

There is no sourced Shaman levelling rotation. Elemental runs use explicit short
rotations with Flame Shock, Searing Totem, Lightning Bolt and (at 40) Chain Lightning
and Lightning Mastery. Enhancement runs use Windfury Weapon with Stormstrike, Flame Shock,
Earth Shock and (at 40) five-stack Maelstrom Lightning Bolt and Rage of the Farseer.
