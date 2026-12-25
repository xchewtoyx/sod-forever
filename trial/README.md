# Disposable level and talent probes

Run the commands from [build.md](build.md) first. These are independent single-player CLI runs with seed 42. Inputs and raw outputs are generated in the working directory. Scripts require Python 3.10+ with assertions enabled.

```sh
e=A
python3 trial/run.py "$e" 20000
python3 trial/probes.py "$e"
python3 trial/sweep.py "$e" >"sweep$e.tsv"
python3 trial/low.py "$e" direct >"direct$e.tsv"
python3 trial/low.py "$e" >"low$e.tsv"
python3 trial/count.py "$e"
python3 trial/report.py "$e" >"fixtures$e.tsv"
python3 trial/layout.py
```

The default scenarios are naked Human Mage or Warlock, 30 seconds, 100 iterations with first-iteration logs, front-facing stationary target at the same level and no requested buffs, allies, consumables or swings. Armor comes from the baseline leveling preset. Its array index is 26 on the fork, 27 on Go and 30 on Rust. The fork receives the preset except for the fixed target and hit probes. Files under results, samples, direct and levels keep each input, output and command. The checked-in TSV files give compact results.

* fixtures lists Corruption timings, actual action counts and DPS. The fork, release and adapted Go use sim --infile. Rust uses sim --gate --request. An exit code of zero may still carry an error or no requested casts. fixed20 is level 60 casting 7322 on the same level-20 target as the lower-level run. 10181 is the level-60 trainer rank.
* prec names the channel or spell, target-level difference and Precision rank. Each uses 20,000 four-second iterations. Count the missiles (7268, or 5143 tag 1 on the fork), Fire Blast 2136 and Frostbolt 205. Miss percentages use misses divided by hits plus crits plus misses. The exact hit probes are independent of these sampled rates.
* corr uses a single Corruption cast, gated on time under one second. The suffix is the talent string. refuse12 and refuse15 use --102 and --02301. funnel spends one point on Improved Health Funnel. invalid-rank, invalid-budget and invalid-tier deliberately test invalid strings. These negatives are excluded from talent samples.
* sweep removes one legal point at a time from public level-60 builds against level 63. Raid buffs and consumables are stripped. direct uses the level-20 or level-30 public test gear, a single action and generated legal first- and second-tier builds. low keeps the broader public rotations in that same setting. These smoke tests use artificial gear and inherited class options. Check which spells actually cast before interpreting any result. No gear legality or raid calibration is established.
* Each sample TSV contains class, talent ID, name, status and player metrics [DPS, TPS, DTPS, HPS, seconds out of mana, sorted pet metrics]. ID 0 is the control and -1 repeats it. Comparisons use 40 iterations per request and four-decimal rounding. Each checked build respects point budget, tiers, maximum ranks and prerequisite IDs and ranks. A changed output establishes sensitivity in that setup only. Unchanged values can indicate unmet conditions or an omitted effect. The overlap of sweep and direct is counted once. The additional low runs have different control availability and are excluded from the matched total.
* layout compares positional names and rank limits. It checks Go tree positions too. Rust uses proto field names for Priest and Warlock, where this comparison cannot check all limits. Holy Binding is named binding_heal. Rust intentionally accepts legacy five-point Improved Starfire despite the current two-rank limit.

No game accuracy, exhaustive support or release readiness are implied.

## Go trial results

The unchanged release accepted 8406 at 20 and returned 27.1203 DPS for 7322 at both player levels on the same target. The scratch change rejected 8406 and yielded 24.9442 and 27.1203. It reads one character level per process, checks top-level direct cast rows, copies baseline attributes and health/mana, scales spell effects, and suppresses max-rank Arcane Intellect below 60. It leaves cap crit and other conversions, race adjustments, pet data, nested rotations, spellbook resolution, automatic cooldowns and many class-specific ranks unverified. The process-global level must never serve concurrent requests. Treat only the requested caster rows as gated.

Precision applied 0/2/4/6 percentage points with physical hit unchanged. The same-level miss floor was zero. Corruption matched 2s versus instant and five ticks of 13 versus 14.3. All four refusal strings and Improved Health Funnel ran. The sweep showed 80/96 responses and direct showed 9/54, with 86/136 distinct IDs responding across those sets. The direct Hunter, Paladin, Rogue and Warrior controls only auto-attacked. The expanded rotations all hit a rank guard and did not run.
