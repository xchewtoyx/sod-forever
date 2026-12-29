#!/usr/bin/env python3
"""Run whole Druid builds through forever-sim and print them beside ForeverDB's results.

The table, the sources and what the two sims do differently are in
mythicsim/docs/druid-builds.md. It fails only when a build is refused.
"""

import argparse
import json
import subprocess
import tempfile

from warrior_builds import Sim, bleeding, cast, compare, debuff, every, no, rage, stacks_below, swing

ECLIPSE = {"auraIsActive": {"auraId": {"spellId": 408255}}}


def energy(op, amount):
    return compare(op, {"currentEnergy": {}}, amount)


def points(op, amount):
    return compare(op, {"currentComboPoints": {}}, amount)


def balance(insect_swarm, moonfire, starfire, wrath=None):
    """Wrath, then the Starfires its Eclipse charges shorten; before Eclipse, Starfire alone."""
    dots = [cast(insect_swarm, no(bleeding(insect_swarm))), cast(moonfire, no(bleeding(moonfire)))]
    return dots + ([cast(starfire, ECLIPSE), cast(wrath)] if wrath else [cast(starfire)])


def cat(rip, bite, rake, shred, shifting_power=None):
    rows = [cast(shifting_power, energy("OpLt", 25))] if shifting_power else []
    return rows + [
        cast(rip, every(no(bleeding(rip)), points("OpGe", 4))),
        cast(bite, every(bleeding(rip), points("OpGe", 5))),
        cast(rake, every(no(bleeding(rake)), points("OpLt", 5))),
        cast(shred),
    ]


def bear(roar, maul, swipe, lacerate=None):
    rows = [cast(5229, rage("OpLt", 60)), cast(roar, no(debuff(roar)))]
    if lacerate:
        left = compare("OpLt", {"dotRemainingTime": {"spellId": {"spellId": lacerate}}}, "4s")
        rows.append(cast(lacerate, {"or": {"vals": [stacks_below(lacerate, 5), left]}}))
    return rows + [cast(maul, rage("OpGe", 25)), cast(swipe, rage("OpGe", 60))]


def restoration(rejuvenation, regrowth, *cooldowns):
    up = {"auraIsActive": {"auraId": {"spellId": rejuvenation}}}
    return [
        *(cast(spell) for spell in cooldowns),
        cast(18562, up),
        cast(rejuvenation, no(up)),
        cast(regrowth),
    ]


FERAL_GEAR = {
    30: [252512, 7731, 273047, 18440, 252450, 286985, 7690, 252460, 252457, 20114]
    + [285190, 9538, 21119, 21566, 284459],
    40: [275002, 19540, 279879, 271810, 286999, 19590, 252527, 252460, 1718, 252466]
    + [275045, 19515, 21565, 21118, 276203],
    60: [279253, 19491, 20059, 18511, 12757, 19587, 226802, 226797, 22749, 226803]
    + [279518, 275984, 17904, 272440, 18531],
}
GEAR = {
    "Balance": {
        30: [252456, 23169, 7684, 286994, 7728, 9448, 286989, 252522, 286988, 254009]
        + [281635, 19525, 273643, 274152, 6691, 273027],
        40: [9429, 7673, 282704, 274613, 1716, 19597, 17721, 20098, 10009, 252532]
        + [19524, 275043, 1713, 273643, 873],
        60: [22267, 22403, 15067, 272411, 280057, 19595, 13253, 18405, 252486, 273887]
        + [275982, 20682, 272438, 13213, 272856, 19315],
    },
    "Cat": FERAL_GEAR,
    "Bear": FERAL_GEAR,
    "Restoration": {
        30: [2721, 23169, 7684, 19533, 9623, 9448, 7049, 252523, 253987, 254001]
        + [274746, 273031, 273643, 274152, 9457, 273052],
        40: [2721, 10769, 19507, 274613, 10020, 19597, 254021, 286429, 7760, 252533]
        + [286428, 274295, 1713, 744, 7721, 9393],
        60: [252561, 20685, 273894, 18510, 22272, 19595, 12554, 14553, 18386, 13954]
        + [275983, 16058, 18470, 272439, 272857, 19312],
    },
}

# (level, talents, ForeverDB's mean, rotation) for each role. The means are of 28 December 2026:
# foreverdb.net/data/builds-compared/druid.json at 60 and /data/sim-defaults.json below it. They
# are damage a second for Balance and the cat, threat for the bear and healing for Restoration.
BUILDS = {
    "Balance": [
        (30, "5032220114001", 124.0, balance(24974, 8927, 8949)),
        (40, "5032220115001351", 219.4, balance(24975, 8929, 8950, 6780)),
        (60, "5532220115001351--5253", 708.79, balance(24977, 9835, 9876, 9912)),
    ],
    "Cat": [
        (30, "-5520000202300101", 84.6, cat(9492, 1328618, 1822, 6800)),
        (40, "-5520000202310212501", 123.6, cat(9493, 22827, 1823, 8992)),
        (60, "050022-53200032123012124001-055", 548.59, cat(9896, 22829, 9904, 9830, 1322605)),
    ],
    "Bear": [
        (30, "-5520000202300101", 66.5, bear(1735, 6809, 780)),
        (40, "-5520000202310212501", 133.3, bear(9490, 8972, 769, 1328616)),
        (60, "050022-50230302123110124011-055", 528.17, bear(9898, 9881, 9908, 1235827)),
    ],
    "Restoration": [
        (30, "5--50530020001", 90.2, restoration(2091, 8940)),
        (40, "503--505300500311", 143.8, restoration(8910, 8941, 17116)),
        (60, "552022011--0553005103113051", 357.91, restoration(9841, 9858, 17116, 1238215)),
    ],
}
SPECS = {"Balance": "balance", "Cat": "feral-cat", "Bear": "feral-bear", "Restoration": "restoration"}
# ForeverDB's fight lengths below 60 and at 60, and what its boss hits a bear for.
LENGTHS = {"Balance": (60, 250), "Cat": (60, 250), "Bear": (120, 180), "Restoration": (75, 180)}
SWINGS = {30: 270, 40: 790, 60: 4000}


# ForeverDB's raid setup, a step at a time through forever-engine, because forever-sim has no field
# for it. Its scrolls and food, and the cat's enchants other than the weapon's are left out.
STEPS = [
    "As forever-sim sends it",
    "Level 63 boss, distance, raid debuffs, length ±10%",
    "Party buffs",
    "Flask, elixirs, mana potion",
    "Enchants",
]
RAID = {
    "Balance": {
        "spec": "balanceDruid",
        "debuffs": ["curseOfElements"],
        "buffs": {"moonkinAura": True, "manaSpringTotem": "TristateEffectRegular"},
        "consumables": {"flaskId": 13512, "spellPowerElixirId": 13454, "schoolElixirIds": [250343]}
        | {"guardianElixirId": 250341, "potId": 13444, "potions": [13444]},
        "enchants": {0: 2543, 1: 8218, 4: 8492, 5: 7665, 6: 7647, 8: 2543, 9: 8492, 14: 2504, 15: 7659},
    },
    "Cat": {
        "spec": "feralCatDruid",
        "debuffs": ["sunderArmor", "faerieFire", "curseOfRecklessness"],
        "buffs": dict.fromkeys(("strengthOfEarthTotem", "graceOfAirTotem", "windfuryTotem"), True),
        "consumables": {"battleElixirId": 13452, "strengthBuffId": 9206, "attackPowerBuffId": 12820},
        "enchants": {14: 2646},
    },
}


def raid_dps(binary, role, step, iterations):
    _, talents, _, rotation = BUILDS[role][-1]
    setup, items = RAID[role], [{"id": item} for item in GEAR[role][60]]
    player = {"class": "ClassDruid", "race": "RaceNightElf", "level": 60, "talentsString": talents}
    player |= {"name": "Raider", setup["spec"]: {"options": {"classOptions": {}}}}
    player |= {"inFrontOfTarget": role != "Cat"}
    party = {"players": [player]}
    raid = {"parties": [party]}
    armor = [0.0] * 30 + [4391.0 if step < 1 else 3731.0]
    encounter = {"duration": 250, "targets": [{"level": 62 if step < 1 else 63, "stats": armor}]}
    if step >= 1:
        encounter["durationVariation"] = 25
        player["distanceFromTarget"] = 5 if role == "Cat" else 20
        raid["debuffs"] = dict.fromkeys(setup["debuffs"], True)
    if step >= 2:
        party["buffs"] = setup["buffs"]
    if step >= 3:
        player["consumables"] = setup["consumables"]
        if role == "Balance":
            potion = {"castSpell": {"spellId": {"otherId": "OtherActionPotion"}}}
            low = compare("OpLe", {"currentManaPercent": {}}, "60%")
            rotation = [{"action": {**potion, "condition": low}}, *rotation]
    if step >= 4:
        for slot, enchant in setup["enchants"].items():
            items[slot]["enchant"] = enchant
    form = {"action": {"activateAura": {"auraId": {"spellId": 24858}}}}
    prepull = [{**form, "doAtValue": {"const": {"val": "-10s"}}}] if role == "Balance" else []
    player["equipment"] = {"items": items}
    player["rotation"] = {"type": "TypeAPL", "prepullActions": prepull, "priorityList": rotation}
    options = {"iterations": iterations, "randomSeed": "1"}
    with tempfile.NamedTemporaryFile("w", suffix=".json") as file:
        json.dump({"raid": raid, "encounter": encounter, "simOptions": options}, file)
        file.flush()
        run = subprocess.run([binary, "sim", "--request", file.name], capture_output=True, text=True)
    if run.returncode:
        raise SystemExit(run.stdout + run.stderr)
    return json.loads(run.stdout)["result"]["raidMetrics"]["dps"]["avg"]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", required=True, help="the forever-sim binary")
    parser.add_argument("--engine", help="the forever-engine binary, for the step by step table")
    parser.add_argument("--iterations", type=int, default=500, help="for each of ten seeds")
    args = parser.parse_args()
    sim = Sim(args.bin, args.iterations)
    print("| Role | Level | Talents | Here | ForeverDB | Difference | Never cast |")
    print("| --- " * 7 + "|")
    for role, builds in BUILDS.items():
        for level, talents, theirs, rotation in builds:
            request = {"class": "druid", "spec": SPECS[role], "level": level, "gear": GEAR[role][level]}
            request |= {"talents_string": talents, "rotation": rotation, "target_level": level}
            request |= {"fight_length": LENGTHS[role][level == 60], "behind_target": role == "Cat"}
            if level == 60 or role == "Bear":
                request["target_level"] = level + 2
            if role == "Bear":
                request["target_swing"] = swing(SWINGS[level])
            ours, error, never = sim(role, request)
            print(f"| {role} | {level} | `{talents}` | {ours:.1f} ± {error:.1f} | {theirs} "
                  f"| {100 * (ours / theirs - 1):+.0f}% | {never} |")
    if args.engine:
        print("\n| Setup, each row added to the last | Balance | Cat |\n" + "| --- " * 3 + "|")
        for step, name in enumerate(STEPS):
            cells = (f"{raid_dps(args.engine, role, step, 10 * args.iterations):.1f}" for role in RAID)
            print(f"| {name} | {' | '.join(cells)} |")
        print(f"| ForeverDB's result | {' | '.join(str(BUILDS[role][-1][2]) for role in RAID)} |")


if __name__ == "__main__":
    main()
