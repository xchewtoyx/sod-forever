"""Replay the five published Shadow builds. See docs/priest-builds.md."""

import argparse
import itertools
import json
import math
import statistics
import subprocess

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


def cast(spell, condition=None):
    action = {"castSpell": {"spellId": {"spellId": spell}}}
    if condition:
        action["condition"] = condition
    return {"action": action}


def run(binary, talents, seed):
    # ForeverDB sim-defaults.json, Shadow at level 60. The CLI takes combat actions
    # only, so spend the first global entering Shadowform.
    form = {"auraIsActive": {"auraId": {"spellId": 15473}}}
    pain = {"dotIsActive": {"spellId": {"spellId": 10894}}}
    rotation = [cast(15473, {"not": {"val": form}}),
                cast(10894, {"not": {"val": pain}}),
                cast(19280), cast(10947), cast(18807)]
    request = dict(level=60, spec="shadow", gear=GEAR, target_level=62,
                   talents_string=talents, fight_length=250, rotation=rotation,
                   iterations=500, seed=seed)
    request["class"] = "priest"
    result = json.loads(subprocess.run([binary], input=json.dumps(request),
                                       capture_output=True, text=True).stdout)
    if result["error"]:
        raise ValueError((talents, result["error"]))
    casts = {row["spell_id"]: row["casts"] for row in result["casts"]}
    assert casts[15473] == 500 and all(casts[s] for s in (10894, 19280, 10947, 18807))
    return result


def standard_error(values):
    return statistics.stdev(values) / math.sqrt(len(values))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", default="mythicsim/target/release/forever-sim")
    args = parser.parse_args()
    print("| Build | Talents | ForeverDB | Here |")
    print("| --- | --- | --- | --- |")
    runs = {}
    for name, talents, mean, se in BUILDS:
        runs[name] = [run(args.bin, talents, seed) for seed in range(1, 11)]
        values = [row["dps"] for row in runs[name]]
        error = standard_error(values)
        print(f"| {name} | `{talents}` | {mean:.2f} ± {se:.3f} | "
              f"{statistics.mean(values):.2f} ± {error:.3f} |", flush=True)

    compared = agreed = 0
    for a, b in itertools.combinations(BUILDS, 2):
        name, _, mean, se = a
        other, _, ref, ref_se = b
        gap = mean - ref
        threshold = 3 * math.hypot(se, ref_se)
        if abs(gap) <= threshold:
            continue
        compared += 1
        paired = [x["dps"] - y["dps"] for x, y in zip(runs[name], runs[other])]
        delta = statistics.mean(paired)
        if delta * gap > 0 and abs(delta) > 3 * standard_error(paired):
            agreed += 1
        else:
            print(f"{name} vs {other}: ForeverDB gap {gap:.2f}, 3 SE {threshold:.3f}, "
                  f"here {delta:.3f} ± {standard_error(paired):.3f}, "
                  f"identical CLI responses: {runs[name] == runs[other]}")
    print(f"Agreed on {agreed} of {compared} separated pairs.")


if __name__ == "__main__":
    main()
