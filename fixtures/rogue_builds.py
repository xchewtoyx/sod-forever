#!/usr/bin/env python3
"""Run whole Rogue builds through forever-sim, beside ForeverDB's results.

The tables and sources are in mythicsim/docs/rogue-builds.md. It fails only when a
build is refused.
"""

import argparse
import collections
import json
import statistics
import subprocess


def compare(op, left, right):
    return {"cmp": {"op": op, "lhs": left, "rhs": {"const": {"val": str(right)}}}}


def points(op, amount): return compare(op, {"currentComboPoints": {}}, amount)
def energy(op, amount): return compare(op, {"currentEnergy": {}}, amount)
def every(*conditions): return {"and": {"vals": list(conditions)}}
def no(condition): return {"not": {"val": condition}}
def debuff(spell): return {"auraIsActive": {"sourceUnit": {"type": "CurrentTarget"}, "auraId": {"spellId": spell}}}
def up(spell): return {"auraIsActive": {"auraId": {"spellId": spell}}}
def bleeding(spell): return {"dotIsActive": {"spellId": {"spellId": spell}}}


def cast(spell, when=None):
    action = {"castSpell": {"spellId": {"spellId": spell}}}
    if when is not None:
        action["condition"] = when
    return {"action": action}


# ForeverDB's modelled priority lists (foreverdb.net/data/sim-defaults.json, read
# 1 January 2027), at level 60 spell ranks. Its poisons (Instant Poison on the main hand,
# Deadly Poison on the off hand) are set on every request; its raid buffs and consumables
# have no field in a forever-sim request and are left out (the doc has the list). Slice and
# Dice is 6774, Eviscerate 11300, Sinister Strike 11294, Backstab 11281, Shank 1329549.
# Assassination's builder is per build: Mutilate (1241584) where the build takes it and
# wears the daggers, Sinister Strike where it does not.
def assassination(builder):
    return [cast(14177, points("OpGe", 5)), cast(11300, points("OpGe", 5)),
            cast(6774, every(no(up(6774)), points("OpGe", 4))), cast(1329549), cast(builder)]


def combat(builder):
    return [cast(13750, energy("OpLt", 40)), cast(13877), cast(11300, points("OpGe", 5)),
            cast(6774, every(no(up(6774)), points("OpGe", 4))), cast(1329549), cast(builder)]


def subtlety():
    return [cast(14278), cast(1325758, points("OpGe", 5)),
            cast(11275, every(no(bleeding(11275)), points("OpGe", 5))),
            cast(11300, points("OpGe", 5)), cast(6774, every(no(up(6774)), points("OpGe", 4))),
            cast(16511, no(debuff(16511))), cast(1329549), cast(11281)]


# ForeverDB's level 60 gear for each tree (sim-defaults.json), in its slot order.
# Assassination's set there carries a sword and an axe and its Mutilate build sims
# Sinister Strike instead; here the two weapons are daggers (272843, 234582), so
# Mutilate itself casts where a build takes it.
GEAR = {
    "Assassination": [22005, 18404, 271955, 272414, 252483, 19587, 271948, 272395, 273928, 273931]
    + [19325, 275981, 280065, 270275, 272843, 234582, 272841],
    "Combat": [22005, 18404, 271955, 272414, 252483, 19587, 271948, 272395, 273928, 273931]
    + [19325, 275981, 270275, 280065, 272843, 272693, 18323],
    "Subtlety": [22005, 18404, 271955, 272414, 252483, 19587, 271948, 272395, 273928, 273931]
    + [275981, 19325, 280065, 18537, 272843, 272693, 272841],
}

# (name, talents, ForeverDB's mean, rotation) for each build ForeverDB compares
# (foreverdb.net/data/builds-compared/rogue.json, read 1 January 2027). Builds two sites
# publish with the same talents share a row.
BUILDS = {
    "Assassination": [
        ("Icy Veins, Wowhead PvE", "00530311231251031-32030302020103-001", 763.31, assassination(1241584)),
        ("Wowhead PvP 2", "30520021251301231-3203-0250300011", 596.71, assassination(1241584)),
        ("Wowhead PvP 1", "32501020201-3203002202-023213231020101", 514.76, assassination(11294)),
    ],
    "Combat": [
        ("Icy Veins Sinister Strike", "00530320201-3200132202012321551", 639.5, combat(11294)),
        ("Icy Veins Backstab", "005303002-3203030202012321351-005", 720.14, combat(11281)),
        ("Wowhead Backstab", "005303002-3203030202012221451-005", 719.59, combat(11281)),
        ("Icy Veins, Wowhead Venom", "00530320241001-320013220201232115", 671.36, combat(11281)),
        ("Wowhead PvP", "32501020201-3203002202-023213231020101", 515.34, combat(11294)),
    ],
    "Subtlety": [
        ("Icy Veins Bleed", "00530301-320003-005230231321101151", 666.27, subtlety()),
        ("Wowhead PvE 1", "005320011-320003-035230031321001151", 671.6, subtlety()),
        ("Wowhead PvE 2", "0053031121135102-02-0052030313210001", 782.62, subtlety()),
        ("Wowhead PvP", "32501020201-3203002202-023213231020101", 519.0, subtlety()),
    ],
}


class Sim:
    """The mean over ten seeds, its standard error, and spells cast under once in ten fights."""

    def __init__(self, binary, iterations):
        self.binary, self.iterations = binary, iterations

    def __call__(self, request):
        means, casts = [], collections.Counter()
        for seed in [1 + step * self.iterations for step in range(10)]:
            body = {"iterations": self.iterations, "seed": seed, **request}
            run = subprocess.run(
                [self.binary], input=json.dumps(body), capture_output=True, text=True
            )
            if run.returncode:
                raise SystemExit(
                    f"{request['talents_string']}: simulator exited {run.returncode}: "
                    f"{run.stderr.strip()}"
                )
            try:
                result = json.loads(run.stdout)
            except json.JSONDecodeError:
                raise SystemExit(
                    f"{request['talents_string']}: simulator printed no JSON: "
                    f"{run.stdout.strip()[:200]}"
                ) from None
            if result["error"]:
                raise SystemExit(f"{request['talents_string']}: {result['error']}")
            means.append(result["dps"])
            casts.update({row["spell_id"]: row["casts"] for row in result["casts"]})
        listed = [
            row["action"]["castSpell"]["spellId"]["spellId"]
            for row in request["rotation"]
            if "castSpell" in row.get("action", {})
        ]
        never = ", ".join(str(spell) for spell in listed if casts[spell] < self.iterations)
        return statistics.mean(means), statistics.stdev(means) / len(means) ** 0.5, never


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", required=True, help="the forever-sim binary")
    parser.add_argument("--iterations", type=int, default=500, help="for each of ten seeds")
    args = parser.parse_args()
    sim = Sim(args.bin, args.iterations)
    for spec, builds in BUILDS.items():
        rows = []
        for name, talents, theirs, preset in builds:
            request = {
                "class": "rogue",
                "spec": spec.lower(),
                "level": 60,
                "target_level": 62,
                "fight_length": 250,
                "behind_target": True,
                "gear": GEAR[spec],
                "imbue_mh": "Instant Poison",
                "imbue_oh": "Deadly Poison",
                "talents_string": talents,
                "rotation": preset,
            }
            rows.append((name, talents, theirs, *sim(request)))
        rows.sort(key=lambda row: -row[3])
        ranks = sorted((row[2] for row in rows), reverse=True)
        print(f"\n### {spec}\n\n| Build | Talents | Here | ForeverDB | Rank here | Rank there | Never cast |")
        print("| --- " * 7 + "|")
        for name, talents, theirs, ours, error, never in rows:
            # A build within three standard errors of a better one shares its place.
            place = 1 + sum(row[3] - ours > 3 * (row[4] ** 2 + error**2) ** 0.5 for row in rows)
            print(f"| {name} | `{talents}` | {ours:.1f} ± {error:.1f} | {theirs} | {place} "
                  f"| {ranks.index(theirs) + 1} | {never} |")


if __name__ == "__main__":
    main()
