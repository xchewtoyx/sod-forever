#!/usr/bin/env python3
"""Run whole Warrior builds through forever-sim and print them beside ForeverDB's results.

The tables, the sources and what the two sims do differently are in
mythicsim/docs/warrior-builds.md. It fails only when a build is refused.
"""

import argparse
import collections
import json
import statistics
import subprocess
import tempfile


def compare(op, left, right):
    return {"cmp": {"op": op, "lhs": left, "rhs": {"const": {"val": str(right)}}}}


def rage(op, amount):
    return compare(op, {"currentRage": {}}, amount)


def every(*conditions):
    return {"and": {"vals": list(conditions)}}


def no(condition):
    return {"not": {"val": condition}}


def debuff(spell):
    return {"auraIsActive": {"sourceUnit": {"type": "CurrentTarget"}, "auraId": {"spellId": spell}}}


def stacks_below(spell, stacks):
    count = {"auraNumStacks": {"sourceUnit": {"type": "CurrentTarget"}, "auraId": {"spellId": spell}}}
    return compare("OpLt", count, stacks)


def cast(spell, when=None, tag=None):
    spell_id = {"spellId": spell} if tag is None else {"spellId": spell, "tag": tag}
    action = {"castSpell": {"spellId": spell_id}}
    if when is not None:
        action["condition"] = when
    return {"action": action}


def bleeding(spell):
    return {"dotIsActive": {"spellId": {"spellId": spell}}}


EXECUTE_PHASE = {"isExecutePhase": {"threshold": "E20"}}
LAST_FIFTH = compare("OpLe", {"remainingTimePercent": {}}, "20%")

# ForeverDB's priority list for each spec, in the one stance that holds most of it. Battle Stance
# is 2457, Defensive 71 and Berserker 2458. ForeverDB keeps Battle Shout (11551) up from the pull at
# no cost; here the Warrior casts it, and again as it runs out.
ROTATIONS = {
    "Arms": [
        cast(2457),
        cast(11551),
        cast(2687, rage("OpLt", 80)),
        cast(1329555),
        cast(20662, EXECUTE_PHASE),
        cast(11574, no(bleeding(11574))),
        cast(21553),
        cast(11585),
        cast(11605),
        cast(11567, every(no(EXECUTE_PHASE), rage("OpGe", 100))),
    ],
    "Fury": [
        cast(2458),
        cast(11551),
        cast(2687, rage("OpLt", 80)),
        cast(1329555),
        cast(12328),
        cast(1719, LAST_FIFTH),
        cast(20662, EXECUTE_PHASE),
        cast(23894),
        cast(1680, tag=1),
        cast(11567, every(no(EXECUTE_PHASE), rage("OpGe", 65))),
    ],
    "Protection": [
        cast(71),
        cast(11551),
        cast(2687),
        cast(2565),
        cast(23925),
        cast(11601),
        cast(11597, stacks_below(11597, 5)),
        cast(11581, no(debuff(11581))),
        cast(11556, no(debuff(11556))),
        cast(11567, rage("OpGe", 50)),
    ],
}

GEAR = {
    "Arms": [20521, 18404, 273946, 272414, 252484, 12936, 271940, 20041, 22672, 273947]
    + [19325, 275981, 280065, 270275, 272840, 272841],
    "Fury": [20521, 18404, 12927, 272414, 252484, 12936, 273945, 20041, 22672, 21995]
    + [19325, 275981, 270275, 280065, 272843, 272693, 18323],
    "Protection": [12620, 19577, 273950, 272415, 12895, 19578, 279264, 13502, 273948, 273951]
    + [279518, 275984, 17904, 272440, 279261, 278992, 19562],
}

# (build, talents, ForeverDB's mean), from foreverdb.net/data/builds-compared/warrior.json of
# 28 December 2026: DPS for Arms and Fury, threat a second for Protection.
BUILDS = {
    "Arms": [
        ("ForeverDB", "30303213032215201-55250000012", 640.29),
        ("Icy Veins, Wowhead PvE", "30303213132215201-05050005012-1", 640.29),
        ("Wowhead PvP", "03303213132215231-55000105", 589.8),
        ("Wowhead Leveling", "04323213132215201-05500105", 589.8),
    ],
    "Fury": [
        ("Icy Veins", "30303213102-050530035122100231", 744.61),
        ("Wowhead Raid 1", "30303213002-050530045122100231", 744.61),
        ("Wowhead Dungeon", "30303213002-051530055120100231", 744.61),
        ("ForeverDB", "3202301-550530055122100231", 696.65),
        ("Wowhead Raid 2", "30303213032-050500250122102231", 664.13),
        ("Wowhead PvP", "03303213002-550011350102122231", 646.61),
    ],
    "Protection": [
        ("ForeverDB best", "3-0505300201-050032120331021351", 1174.66),
        ("Icy Veins Raid", "3-0505000501-050032120331021351", 1092.8),
        ("Icy Veins Dungeon", "02-0550010501-050033120301221351", 1052.92),
        ("Wowhead Dungeon 1", "04-05050005-050233120301021351", 1044.96),
        ("Wowhead Standard", "04-05050005-050530120301021351", 1033.14),
        ("ForeverDB", "3500301--250533120330021351", 1029.11),
        ("Wowhead Impale", "35301003002-02-050530120301021351", 1024.38),
        ("Wowhead Dungeon 2", "353030130020152-05-050033120301", 598.76),
        ("Wowhead Fury-prot", "3-050501350122120031-050230120301", 596.64),
        ("Wowhead PvP", "-05050135-0530301230012013", 540.19),
        ("Wowhead Dual Wield", "35303013002-050530055120100031", 459.3),
    ],
}

# ForeverDB's level 40 build and gear, in the levelling guides' order; the doc has the assumptions.
LEVELLING = {
    "Arms": {
        "talents": "30303213032215201",
        "foreverdb": 124.5,
        "gear": [7719, 281657, 277236, 274612, 1981, 19581, 867, 20089, 10330, 250546]
        + [19515, 275044, 286646, 1982, 287070],
        "rotation": [
            cast(2457),
            cast(11549),
            cast(2687),
            cast(20660, EXECUTE_PHASE),
            cast(11554, no(debuff(11554))),
            cast(11572, no(bleeding(11572))),
            cast(7887),
            cast(12294),
            cast(8820, rage("OpGe", 40)),
            cast(11565, rage("OpGe", 80)),
        ],
    },
    "Fury": {
        "talents": "-350530005120100231",
        "foreverdb": 183.5,
        "gear": [7719, 281657, 277236, 274612, 1981, 19581, 867, 20089, 10330, 250546]
        + [19515, 275044, 286646, 8708, 2164, 287070],
        "rotation": [
            cast(2458),
            cast(11549),
            cast(2687),
            cast(12328),
            cast(20660, EXECUTE_PHASE),
            cast(1680, tag=1),
            cast(23881),
            cast(1329555, rage("OpLe", 30)),
            cast(18499),
            cast(11565, rage("OpGe", 70)),
        ],
    },
    "Protection": {
        "talents": "--250430123001001351",
        "foreverdb": 334.1,
        "gear": [20640, 10711, 277236, 271810, 274428, 19581, 287012, 250557, 277241, 14549]
        + [275000, 275045, 21565, 21118, 274995, 7726, 13137],
        "rotation": [
            cast(71),
            cast(11549),
            cast(2565),
            cast(2687),
            cast(7379),
            cast(23922),
            cast(8205, no(debuff(8205))),
            cast(11554, no(debuff(11554))),
            cast(11572, no(bleeding(11572))),
            cast(8380, stacks_below(8380, 5)),
            cast(11565, rage("OpGe", 60)),
        ],
    },
}


def swing(damage):
    """ForeverDB's boss: this much before armor, 15% either way, every 2 seconds."""
    return {"min_damage": damage * 0.85, "max_damage": damage * 1.15, "speed": 2}


class Sim:
    def __init__(self, binary, iterations):
        self.binary, self.iterations = binary, iterations

    def __call__(self, spec, request):
        """The mean over ten seeds (threat for a tank, healing for a healer), its standard error, and
        the listed spells cast under once in ten fights, which a silent rotation fault would hide."""
        metric = {"Protection": "tps", "Bear": "tps", "Restoration": "hps"}.get(spec, "dps")
        means, casts = [], collections.Counter()
        # A run's fights are seeded upward from its own seed, so close seeds share their fights.
        for seed in range(1, 10 * self.iterations, self.iterations):
            body = {"class": "warrior", "iterations": self.iterations, "seed": seed, **request}
            run = subprocess.run([self.binary], input=json.dumps(body), capture_output=True, text=True)
            result = json.loads(run.stdout)
            if result["error"]:
                raise SystemExit(f"{spec} {request['talents_string']}: {result['error']}")
            means.append(result[metric])
            casts.update({row["spell_id"]: row["casts"] for row in result["casts"]})
        listed = [row["action"]["castSpell"]["spellId"]["spellId"] for row in request["rotation"]]
        never = ", ".join(str(spell) for spell in listed if casts[spell] < self.iterations)
        return statistics.mean(means), statistics.stdev(means) / len(means) ** 0.5, never


def level_60(sim, spec):
    request = {"level": 60, "target_level": 62, "gear": GEAR[spec], "rotation": ROTATIONS[spec]}
    tank = {"fight_length": 180, "target_swing": swing(4000)}
    request |= tank if spec == "Protection" else {"fight_length": 250, "execute_phase": True}
    rows = [(name, talents, mean, *sim(spec, {**request, "talents_string": talents}))
            for name, talents, mean in BUILDS[spec]]
    rows.sort(key=lambda row: -row[3])
    ranks = sorted((row[2] for row in rows), reverse=True)
    print(f"\n### {spec}\n\n| Build | Talents | Here | ForeverDB | Rank here | Rank there | Never cast |")
    print("| --- " * 7 + "|")
    for name, talents, theirs, ours, error, never in rows:
        # A build within three standard errors of a better one shares its place.
        place = 1 + sum(row[3] - ours > 3 * (row[4] ** 2 + error**2) ** 0.5 for row in rows)
        print(f"| {name} | `{talents}` | {ours:.1f} ± {error:.1f} | {theirs} | {place} "
              f"| {ranks.index(theirs) + 1} | {never} |")


def levelling(sim):
    print("\n### Level 40\n\n| Tree | Talents | Here | ForeverDB | Never cast |\n" + "| --- " * 5 + "|")
    for spec, case in LEVELLING.items():
        request = {"level": 40, "target_level": 40, "fight_length": 60, "gear": case["gear"]}
        request |= {"talents_string": case["talents"], "rotation": case["rotation"]}
        if spec == "Protection":
            request |= {"target_level": 42, "fight_length": 120, "target_swing": swing(790)}
        else:
            request["execute_phase"] = True
        ours, error, never = sim(spec, request)
        print(f"| {spec} | `{case['talents']}` | {ours:.1f} ± {error:.1f} "
              f"| {case['foreverdb']} | {never} |")


# ForeverDB's raid setup, a step at a time through forever-engine, because forever-sim has no field
# for most of it. Enchants are by slot; its one-handed weapon enchant and scrolls are left out.
STEPS = [
    "Level 62 target, from the front, nothing else",
    "Level 63 boss, raid armor debuffs, length ±10%",
    "From behind",
    "Execute in the last fifth",
    "Totems, Leader of the Pack, elixirs, food",
    "Enchants, Mighty Rage Potion",
]
ENCHANTS = {0: 2543, 1: 856, 3: 7667, 4: 1891, 5: 1885, 6: 2563, 8: 2543, 9: 8491}


def raid_request(spec, talents, step, iterations):
    items = [{"id": item} for item in GEAR[spec]]
    rotation = list(ROTATIONS[spec])
    player = {"class": "ClassWarrior", "race": "RaceHuman", "level": 60, "talentsString": talents}
    player |= {"name": "Levelling", "inFrontOfTarget": step < 2}
    player["dpsWarrior"] = {"options": {"classOptions": {}}}
    party = {"players": [player]}
    raid = {"parties": [party]}
    armor = [0.0] * 30 + [4391.0 if step < 1 else 3731.0]
    encounter = {"duration": 250, "targets": [{"level": 62 if step < 1 else 63, "stats": armor}]}
    if step >= 1:
        encounter["durationVariation"] = 25
        raid["debuffs"] = {"sunderArmor": True, "faerieFire": True, "curseOfRecklessness": True}
    if step >= 3:
        encounter |= {f"executeProportion{share}": share / 100 for share in (20, 25, 35, 45, 90)}
    if step >= 4:
        totems = "strengthOfEarthTotem", "graceOfAirTotem", "windfuryTotem"
        party["buffs"] = dict.fromkeys((*totems, "leaderOfThePack"), True)
        elixirs = {"battleElixirId": 13452, "strengthBuffId": 12451, "attackPowerBuffId": 12460}
        player["consumables"] = {**elixirs, "foodId": 20452}
    if step >= 5:
        for slot, enchant in ENCHANTS.items():
            items[slot]["enchant"] = enchant
        if spec == "Arms":
            items[14]["enchant"] = 8215
        player["consumables"] |= {"potId": 13442, "potions": [13442]}
        potion = {"castSpell": {"spellId": {"otherId": "OtherActionPotion"}}}
        rotation.insert(1, {"action": {**potion, "condition": rage("OpLe", 40)}})
    if spec == "Arms":
        items.insert(15, {})
    player["equipment"] = {"items": items}
    player["rotation"] = {"type": "TypeAPL", "priorityList": rotation}
    return {"raid": raid, "encounter": encounter,
            "simOptions": {"iterations": iterations, "randomSeed": "1"}}


def steps(binary, iterations):
    def dps(spec, talents, step):
        with tempfile.NamedTemporaryFile("w", suffix=".json") as file:
            json.dump(raid_request(spec, talents, step, iterations), file)
            file.flush()
            run = subprocess.run([binary, "sim", "--request", file.name], capture_output=True, text=True)
        if run.returncode:
            raise SystemExit(run.stdout + run.stderr)
        return json.loads(run.stdout)["result"]["raidMetrics"]["dps"]["avg"]

    arms, fury = BUILDS["Arms"][0], BUILDS["Fury"][0]
    # The same Fury build without Improved Whirlwind, its two points left unspent.
    without = fury[1].removesuffix("231") + "031"
    print("\n### ForeverDB's setup, a step at a time\n")
    print("| Setup, each row added to the last | Arms | Fury | Improved Whirlwind |\n" + "| --- " * 4 + "|")
    for step, name in enumerate(STEPS):
        whole = dps("Fury", fury[1], step)
        lost = 100 * (1 - dps("Fury", without, step) / whole)
        print(f"| {name} | {dps('Arms', arms[1], step):.1f} | {whole:.1f} | {lost:.1f}% |")
    print(f"| ForeverDB's result | {arms[2]} | {fury[2]} | 1.05% |")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", required=True, help="the forever-sim binary")
    parser.add_argument("--engine", help="the forever-engine binary, for the step by step table")
    parser.add_argument("--iterations", type=int, default=500, help="for each of ten seeds")
    args = parser.parse_args()
    sim = Sim(args.bin, args.iterations)
    for spec in BUILDS:
        level_60(sim, spec)
    levelling(sim)
    if args.engine:
        steps(args.engine, 10 * args.iterations)


if __name__ == "__main__":
    main()
