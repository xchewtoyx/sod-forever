"""Replay the published Elemental, Enhancement and Restoration Shaman builds at 60. See docs/shaman-builds.md."""

import argparse
import itertools
import json
import math
import statistics
import subprocess

# ForeverDB sim-defaults.json and builds-compared/shaman.json, 1 January 2027 (build 71619).
ITERATIONS = 500
BATCHES = 10
ELE_GEAR = [22267, 22403, 15067, 272411, 280057, 19595, 20133, 18405,
            252486, 276541, 275982, 20682, 272438, 13213, 272856, 19315]
ELE_BUILDS = [
    ("Wowhead Shamanistic Focus 1", "4500331023101351-05500001-053", 729.85, .231),
    ("Icy Veins max throughput", "5500331023001351-053-053020001", 728.98, .230),
    ("ForeverDB dungeon", "5505331023021351-052-05", 728.68, .228),
    ("Icy Veins PvP/leveling", "5500331023101351-052-053002001", 728.60, .230),
    ("Wowhead raid", "3500331023101351-04-053150001001", 721.84, .227),
    ("Icy Veins raid support", "4500331023001351-04-053150001001", 721.78, .227),
    ("Wowhead Shamanistic Focus 3", "0505301303121351-2522000130012", 659.83, .248),
    ("Wowhead Ele/Resto hybrid", "050530120312134--05300213140101", 657.15, .202),
]

ENH_GEAR = [12587, 18404, 271955, 272414, 252484, 19587, 273933, 20043,
            22748, 273935, 19325, 275981, 280065, 270275, 272840]
ENH_BUILDS = [
    ("Wowhead raid", "053303102-053030310051212151-01", 657.53, .290),
    ("Icy Veins endgame PvE", "053303102-055030110051212251", 651.20, .290),
    ("Icy Veins solo/dungeon", "503001-055030110051212251-053", 650.66, .269),
    ("ForeverDB dungeon", "05-055230310551012251-05", 644.94, .290),
    ("Wowhead dungeon", "053303102-053030310031202251-03", 640.35, .283),
    ("Wowhead PvP 1", "05350310001-2502300130212122-050002", 568.72, .266),
    ("Wowhead PvP 2", "-0512300131012-0530523315003101", 542.36, .248),
]

RESTO_GEAR = [252561, 20685, 22234, 18510, 10020, 13969, 18409, 14553,
              18386, 13954, 275983, 16058, 272439, 11302, 272857, 19312]
RESTO_BUILDS = [
    ("Wowhead PvP", "-2552000100002-3530003315013151", 366.02, .138),
    ("Icy Veins / Wowhead raid 1", "-055-5530003315513151", 365.95, .139),
    ("Wowhead raid 2 / dungeon", "-2552000100002-5530003115013151", 365.95, .139),
    ("ForeverDB healing", "--5533523315513151", 359.41, .174),
]


def cast(spell, condition=None):
    action = {"castSpell": {"spellId": {"spellId": spell}}}
    if condition:
        action["condition"] = condition
    return {"action": action}


def totem_down(kind):
    return {"cmp": {"op": "OpLe", "lhs": {"totemRemainingTime": {"totemType": kind}},
                    "rhs": {"const": {"val": "0s"}}}}


def ele_rotation():
    # ForeverDB sim-defaults.json, Elemental at level 60: Searing Totem, Flame Shock, Lightning Bolt.
    fs = {"not": {"val": {"dotIsActive": {"spellId": {"spellId": 10448}}}}}
    return [cast(10438, totem_down("Fire")), cast(10448, fs), cast(15208)]


def enh_rotation():
    # ForeverDB sim-defaults.json, Enhancement at level 60: Windfury Totem, Searing Totem,
    # Stormstrike on CD, 5-stack Maelstrom Lightning Bolt, Flame Shock kept up, Earth Shock > 40% mana.
    mw5 = {"cmp": {"op": "OpGe", "lhs": {"auraNumStacks": {"auraId": {"spellId": 408505}}},
                   "rhs": {"const": {"val": "5"}}}}
    fs = {"not": {"val": {"dotIsActive": {"spellId": {"spellId": 10448}}}}}
    mana40 = {"cmp": {"op": "OpGt", "lhs": {"currentManaPercent": {}},
                      "rhs": {"const": {"val": "40%"}}}}
    return [cast(10614, totem_down("Air")), cast(10438, totem_down("Fire")),
            cast(17364), cast(15208, mw5), cast(10448, fs), cast(10414, mana40)]


def resto_rotation():
    # ForeverDB sim-defaults.json, Restoration at level 60: Water Shield, Mana Tide <= 75%,
    # Nature's Swiftness on CD, Riptide kept up, Chain Heal filler.
    no_ws = {"not": {"val": {"auraIsActive": {"auraId": {"spellId": 408510}}}}}
    mana75 = {"cmp": {"op": "OpLe", "lhs": {"currentManaPercent": {}},
                      "rhs": {"const": {"val": "75%"}}}}
    no_rt = {"not": {"val": {"auraIsActive": {"auraId": {"spellId": 1239243}}}}}
    return [cast(408510, no_ws), cast(1325256, mana75), cast(16188),
            cast(1239243, no_rt), cast(10623)]


def run(binary, spec, gear, rotation, talents, seed, required, imbue_mh=None,
        fight_length=250, target_level=62):
    request = dict(level=60, spec=spec, gear=gear, target_level=target_level,
                   talents_string=talents, fight_length=fight_length, rotation=rotation,
                   iterations=ITERATIONS, seed=seed)
    request["class"] = "shaman"
    if imbue_mh:
        request["imbue_mh"] = imbue_mh
    result = json.loads(subprocess.run([binary], input=json.dumps(request),
                                       capture_output=True, text=True).stdout)
    if result["error"]:
        raise ValueError((spec, talents, result["error"]))
    casts = {row["spell_id"]: row["casts"] for row in result["casts"]}
    assert all(casts.get(spell, 0) > 0 for spell in required), (spec, talents, casts)
    return result


def standard_error(values):
    return statistics.stdev(values) / math.sqrt(len(values))


def compare(binary, title, spec, gear, rotation, builds, required, imbue_mh=None,
            metric="dps", fight_length=250, target_level=62):
    print(f"\n### {title}\n")
    print("| Build | Talents | ForeverDB | Here |")
    print("| --- | --- | --- | --- |")
    seeds = [1 + batch * ITERATIONS for batch in range(BATCHES)]
    runs = {}
    for name, talents, mean, se in builds:
        runs[name] = [run(binary, spec, gear, rotation, talents, seed, required,
                          imbue_mh, fight_length, target_level)
                      for seed in seeds]
        values = [row[metric] for row in runs[name]]
        error = standard_error(values)
        print(f"| {name} | `{talents}` | {mean:.2f} ± {se:.3f} | "
              f"{statistics.mean(values):.2f} ± {error:.3f} |", flush=True)

    compared = agreed = 0
    close = []
    for a, b in itertools.combinations(builds, 2):
        name, _, mean, se = a
        other, _, ref, ref_se = b
        gap = mean - ref
        threshold = 3 * math.hypot(se, ref_se)
        if abs(gap) <= threshold:
            close.append((name, other, gap, threshold))
            continue
        compared += 1
        paired = [x[metric] - y[metric] for x, y in zip(runs[name], runs[other])]
        delta = statistics.mean(paired)
        se_paired = standard_error(paired)
        if delta * gap > 0 and abs(delta) > 3 * se_paired:
            agreed += 1
        else:
            print(f"{name} vs {other}: ForeverDB gap {gap:.2f}, 3 SE {threshold:.3f}, "
                  f"here {delta:.3f} ± {se_paired:.3f}, "
                  f"identical CLI responses: {runs[name] == runs[other]}")
    for name, other, gap, threshold in close:
        print(f"Too close to rank: {name} vs {other} (gap {gap:+.2f}, 3 SE {threshold:.3f})")
    print(f"Agreed on {agreed} of {compared} separated pairs.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", default="mythicsim/target/release/forever-sim")
    args = parser.parse_args()
    compare(args.bin, "Elemental", "elemental", ELE_GEAR, ele_rotation(), ELE_BUILDS,
            (10438, 10448, 15208))
    compare(args.bin, "Enhancement", "enhancement", ENH_GEAR, enh_rotation(), ENH_BUILDS,
            (10614, 10438, 17364, 10448, 10414), imbue_mh="Windfury Weapon")
    compare(args.bin, "Restoration", "restoration", RESTO_GEAR, resto_rotation(),
            RESTO_BUILDS, (408510, 1325256, 16188, 1239243, 10623),
            metric="hps", fight_length=180, target_level=60)


if __name__ == "__main__":
    main()
