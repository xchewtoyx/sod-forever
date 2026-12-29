#!/usr/bin/env python3
"""Run ForeverDB's whole Retribution builds through forever-engine and print them beside its results.

The tables, the sources and what the two sims do differently are in
mythicsim/docs/paladin-builds.md. forever-sim can't run these builds: it refuses their Holy and
Protection talents. It fails only when the engine refuses a build.
"""

import argparse
import json
import subprocess
import tempfile

from warrior_builds import ENCHANTS, cast, compare, every, no

JUDGEMENT, HOLY_STRIKE = 20271, 10333
CRUSADER, COMMAND, RIGHTEOUSNESS = 20308, 20920, 20293
STORED_COMMAND = 1311703


def up(spell):
    return {"auraIsActive": {"auraId": {"spellId": spell}}}


# ForeverDB's priority list: Seal of the Crusader at the pull, then Seal of Command, with one swing
# under Seal of Righteousness, which it doesn't judge, once Unsealed Wrath has stored three Commands,
# if 6 seconds and the mana for two rounds are left.
STORED = {"auraNumStacks": {"auraId": {"spellId": STORED_COMMAND}}}
TWIST = every(
    up(COMMAND),
    compare("OpGe", STORED, 3),
    compare("OpGt", {"remainingTime": {}}, "6s"),
    compare("OpGt", {"currentMana": {}}, 936),
)
ROTATION = [
    cast(CRUSADER, compare("OpLt", {"currentTime": {}}, "1s")),
    cast(JUDGEMENT, no(up(RIGHTEOUSNESS))),
    cast(COMMAND, every(no(up(COMMAND)), no(every(up(RIGHTEOUSNESS), up(STORED_COMMAND))))),
    cast(HOLY_STRIKE),
    cast(RIGHTEOUSNESS, TWIST),
]

# The set on ForeverDB's Retribution page, head to main hand.
GEAR = [250599, 18404, 273910, 272414, 252484, 12936, 271940, 20041, 22672, 273911]
GEAR += [19325, 275981, 280065, 270275, 272840]

# The main causes of the difference, which `causes` measures.
MAIN = "Windfury Totem and Judgement of the Crusader."

# (build, talents, ForeverDB's DPS, its standard error, what moves its rank), from
# foreverdb.net/data/builds-compared/paladin.json of 28 December 2026.
BUILDS = [
    ("Icy Veins, Wowhead", "050050002-503-05233011201301351", 604.98, 0.278, ""),
    ("Wowhead Retribution", "050050002-503-50233011201301351", 604.98, 0.278,
     "No Benediction, so mana for fewer swaps of seal. ForeverDB leaves Benediction out."),
    ("ForeverDB", "0502521022--05233021201301351", 601.14, 0.277,
     "Reverence pays for more swaps of seal. ForeverDB leaves Reverence out."),
    ("Icy Veins Shockadin", "05025210220101--0523301120130135", 545.3, 0.252, ""),
    ("Wowhead Shockadin 1", "05025210221021--0523320120130033", 540.7, 0.25, ""),
    ("Wowhead Shockadin 2", "50025010222101--5023310120130135", 530.8, 0.244, ""),
]

# ForeverDB's damage a second by ability for its own build, from its page's data.
SPELLS = {"Melee": 215, "Seal of Command": 157.1, "Holy Strike": 94.1}
SPELLS |= {"Judgement of Command": 80.7, "Windfury Totem": 44.4, "Seal of Righteousness": 10.7}
IDS = {20424: "Seal of Command", HOLY_STRIKE: "Holy Strike", 20968: "Judgement of Command"}
IDS |= {25713: "Seal of Righteousness"}


def request(talents, iterations, seed):
    """ForeverDB's setup: 250 seconds on a level 63 boss with 471 armor left, everything buffed."""
    items = [{"id": item, **({"enchant": ENCHANTS[slot]} if slot in ENCHANTS else {})}
             for slot, item in enumerate(GEAR)]
    items[14]["enchant"] = 8215
    player = {
        "class": "ClassPaladin", "race": "RaceHuman", "level": 60, "name": "Retribution",
        "talentsString": talents, "inFrontOfTarget": False, "equipment": {"items": items},
        "retributionPaladin": {"options": {"classOptions": {}}},
        "buffs": {"greaterBlessingOfMight": True},
        "consumables": {
            "flaskId": 13512, "spellPowerElixirId": 13454, "battleElixirId": 13452,
            "strengthBuffId": 12451, "attackPowerBuffId": 12460, "guardianElixirId": 20007,
            "foodId": 20452, "scrollStr": True, "scrollAgi": True, "mhImbueId": 22756,
        },
        "rotation": {"type": "TypeAPL", "priorityList": ROTATION},
    }
    totems = "strengthOfEarthTotem", "graceOfAirTotem", "windfuryTotem"
    party = {"players": [player], "buffs": dict.fromkeys((*totems, "leaderOfThePack"), True)}
    party["buffs"]["manaSpringTotem"] = "TristateEffectRegular"
    debuffs = "sunderArmor", "faerieFire", "curseOfRecklessness", "curseOfElements"
    return {
        "raid": {"parties": [party], "debuffs": dict.fromkeys(debuffs, True)},
        "encounter": {"duration": 250, "targets": [{"level": 63, "stats": [0.0] * 30 + [3731.0]}]},
        "simOptions": {"iterations": iterations, "randomSeed": str(seed)},
    }


def run(engine, body):
    with tempfile.NamedTemporaryFile("w", suffix=".json") as file:
        json.dump(body, file)
        file.flush()
        done = subprocess.run([engine, "sim", "--request", file.name], capture_output=True, text=True)
    if done.returncode:
        raise SystemExit(done.stdout + done.stderr)
    return json.loads(done.stdout)["result"]["raidMetrics"]["parties"][0]["players"][0]


def damage(player):
    """Damage a second by ability."""
    seconds = player["dps"]["avg"] / sum(target.get("damage", 0) for action in player["actions"]
                                         for target in action["targets"])
    found = dict.fromkeys(SPELLS, 0.0)
    for action in player["actions"]:
        dealt = seconds * sum(target.get("damage", 0) for target in action["targets"])
        if dealt:
            swing = "Windfury Totem" if action["id"].get("tag") == 25584 else "Melee"
            found[IDS.get(action["id"].get("spellId"), swing)] += dealt
    return found


def never(player):
    """The rotation's spells cast under once in ten fights, which a silent fault would hide."""
    casts = {action["id"].get("spellId"): sum(target.get("casts", 0) for target in action["targets"])
             for action in player["actions"]}
    casts[JUDGEMENT] = casts.get(20968, 0)
    listed = [row["action"]["castSpell"]["spellId"]["spellId"] for row in ROTATION]
    return ", ".join(str(spell) for spell in listed if 10 * casts.get(spell, 0) < casts[CRUSADER])


def builds(engine, iterations):
    rows = []
    for name, talents, theirs, their_error, why in BUILDS:
        player = run(engine, request(talents, iterations, 1))
        dps = player["dps"]
        error = dps["stdev"] / iterations**0.5
        rows.append((name, talents, theirs, their_error, dps["avg"], error, never(player), why))
    rows.sort(key=lambda row: -row[4])

    def place(value, error, others):
        """A build within three standard errors of a better one shares its place."""
        return 1 + sum(mean - value > 3 * (other**2 + error**2) ** 0.5 for mean, other in others)

    here, there = [row[4:6] for row in rows], [row[2:4] for row in rows]
    print("| Build | Talents | Here | ForeverDB | Difference | Rank here | Rank there | Why | Never cast |")
    print("| --- " * 9 + "|")
    for name, talents, theirs, their_error, ours, error, unused, why in rows:
        print(f"| {name} | `{talents}` | {ours:.1f} ± {error:.1f} | {theirs} | {ours / theirs - 1:+.1%} "
              f"| {place(ours, error, here)} | {place(theirs, their_error, there)} | {f'{MAIN} {why}'.strip()} | {unused} |")


def causes(engine, iterations):
    """ForeverDB's own build with each thing the two sims do differently taken away in turn."""
    body = request(BUILDS[2][1], iterations, 1)
    party = body["raid"]["parties"][0]
    print("\n| Setup, each row added to the last | DPS |", *(f"{name} |" for name in SPELLS))
    print("| --- " * (2 + len(SPELLS)) + "|")

    def row(name):
        player = run(engine, body)
        cells = " | ".join(f"{value:.1f}" for value in damage(player).values())
        print(f"| {name} | {player['dps']['avg']:.1f} | {cells} |")

    row("As above")
    # The opening seal is still cast, but Seal of Command replaces it unjudged.
    unjudged = cast(JUDGEMENT, every(no(up(RIGHTEOUSNESS)), no(up(CRUSADER))))
    party["players"][0]["rotation"]["priorityList"] = [ROTATION[0], unjudged, *ROTATION[2:]]
    row("No Judgement of the Crusader")
    del party["buffs"]["windfuryTotem"]
    row("No Windfury Totem")
    body["encounter"]["targets"][0]["stats"][30] -= 505
    row("Boss armor 471, not 976")
    print(f"| ForeverDB | 602.1 | {' | '.join(map(str, SPELLS.values()))} |")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--engine", required=True, help="the forever-engine binary")
    parser.add_argument("--iterations", type=int, default=5000)
    args = parser.parse_args()
    builds(args.engine, args.iterations)
    causes(args.engine, args.iterations)


if __name__ == "__main__":
    main()
