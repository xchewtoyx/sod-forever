"""Replay the published Shadow, Discipline and Holy Priest builds at 60. See docs/priest-builds.md."""

import argparse
import itertools
import json
import math
import statistics
import subprocess

ITERATIONS = 500
BATCHES = 10
GEAR = [22267, 19426, 273922, 272411, 280057, 19595, 18407, 18405, 22342,
        273923, 20682, 22339, 272438, 13213, 272856, 19309, 13396]
# ForeverDB builds-compared/priest.json, 1 January 2027. Mean DPS and standard error.
BUILDS = [
    ("Icy Veins", "00530400003-3-50042101251312051", 674.74, .235),
    ("Wowhead raid", "00530200103-3-50042201251312051", 668.88, .236),
    ("Wowhead dungeon", "00530200003--40542201251312051", 661.80, .243),
    ("Wowhead PvP", "00530020033-3-45002221211312051", 654.20, .230),
    ("ForeverDB dungeon", "005004--50552201251312251", 564.24, .230),
]

HEAL_GEAR = [260212, 20685, 273926, 18510, 14154, 19595, 20717, 18327, 18386,
             275609, 275983, 16058, 18469, 272439, 272857, 19312, 279246]
DISC_BUILDS = [
    ("Wowhead raid", "005005031330011531-0350501303", 353.36, .143),
    ("Wowhead dungeon", "025015021330011531-0150510303", 351.62, .145),
    ("ForeverDB healing", "005305031330011531-0250500302", 349.60, .153),
    ("Icy Veins Mitigation Machine", "005005031330011531-30505103102", 336.70, .203),
    ("Wowhead PvP", "0053002013332115-320500330001-05", 317.77, .272),
]
HOLY_BUILDS = [
    ("Wowhead General Raid", "00500502133001-33205003030111531", 357.85, .131),
    ("Wowhead Throughput Raid", "00500503033001-33500103130111531", 357.74, .130),
    ("Icy Veins Full Throttle", "00530300133001-03505103030021531", 357.27, .135),
    ("Wowhead dungeon", "005005031330001-0350500303012143", 357.24, .129),
    ("ForeverDB healing", "00510503103-03505103030121531", 346.39, .158),
    ("Wowhead PvP", "005305201333011331-3020511302", 341.45, .171),
]


def cast(spell, condition=None):
    action = {"castSpell": {"spellId": {"spellId": spell}}}
    if condition:
        action["condition"] = condition
    return {"action": action}


def shadow_rotation():
    # ForeverDB sim-defaults.json, Shadow at level 60. The CLI takes combat actions
    # only, so spend the first global entering Shadowform.
    form = {"auraIsActive": {"auraId": {"spellId": 15473}}}
    pain = {"dotIsActive": {"spellId": {"spellId": 10894}}}
    return [cast(15473, {"not": {"val": form}}),
            cast(10894, {"not": {"val": pain}}),
            cast(19280), cast(10947), cast(18807)]


def healer_rotation():
    # ForeverDB sim-defaults.json and builds-compared/priest.json at level 60: spec cooldowns,
    # Renew kept up, Power Word: Shield, and Heal filler. Untalented spells are skipped.
    no_renew = {"not": {"val": {"auraIsActive": {"auraId": {"spellId": 10929}}}}}
    return [cast(10060), cast(14751), cast(1240827), cast(1316995),
            cast(10929, no_renew), cast(10901), cast(6064)]


def run(binary, spec, gear, rotation, talents, seed, required,
        fight_length=250, target_level=62, shadowform=False):
    request = dict(level=60, spec=spec, gear=gear, target_level=target_level,
                   talents_string=talents, fight_length=fight_length, rotation=rotation,
                   iterations=ITERATIONS, seed=seed)
    request["class"] = "priest"
    result = json.loads(subprocess.run([binary], input=json.dumps(request),
                                       capture_output=True, text=True).stdout)
    if result["error"]:
        raise ValueError((spec, talents, result["error"]))
    casts = {row["spell_id"]: row["casts"] for row in result["casts"]}
    if shadowform:
        assert casts[15473] == ITERATIONS
    assert all(casts.get(s, 0) > 0 for s in required), (spec, talents, casts)
    return result


def standard_error(values):
    return statistics.stdev(values) / math.sqrt(len(values))


def compare(binary, title, spec, gear, rotation, builds, required,
            metric="dps", fight_length=250, target_level=62, shadowform=False):
    print(f"\n### {title}\n")
    print("| Build | Talents | ForeverDB | Here |")
    print("| --- | --- | --- | --- |")
    seeds = [1 + batch * ITERATIONS for batch in range(BATCHES)]
    runs = {}
    for name, talents, mean, se in builds:
        runs[name] = [run(binary, spec, gear, rotation, talents, seed, required,
                          fight_length, target_level, shadowform)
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
    compare(args.bin, "Shadow", "shadow", GEAR, shadow_rotation(), BUILDS,
            (10894, 19280, 10947, 18807), shadowform=True)
    compare(args.bin, "Discipline", "discipline", HEAL_GEAR, healer_rotation(), DISC_BUILDS,
            (14751, 1316995, 10929, 10901, 6064),
            metric="hps", fight_length=180, target_level=60)
    compare(args.bin, "Holy", "holy", HEAL_GEAR, healer_rotation(), HOLY_BUILDS,
            (10929, 10901, 6064),
            metric="hps", fight_length=180, target_level=60)


if __name__ == "__main__":
    main()
