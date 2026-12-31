#!/usr/bin/env python3
"""Replay the public levelling trial against the compact forever-sim CLI."""

import argparse
import csv
import json
import math
import subprocess
from pathlib import Path


def cast(spell, once=False):
    action = {"castSpell": {"spellId": {"spellId": spell}}}
    if once:
        action["condition"] = {
            "cmp": {"op": "OpLt", "lhs": {"currentTime": {}}, "rhs": {"const": {"val": "1s"}}}
        }
    return {"rotation": [{"action": action}]}


class Sim:
    def __init__(self, binary):
        self.binary = binary

    def __call__(self, level, cls="mage", *, spell=None, **fields):
        request = {"class": cls, "level": level, **fields}
        if spell is not None:
            request.update(cast(spell, once=spell == 6222))
        run = subprocess.run(
            [self.binary], input=json.dumps(request), capture_output=True, text=True, timeout=120
        )
        try:
            result = json.loads(run.stdout)
            error = result["error"]
            if run.returncode == 0 and error is None:
                if math.isfinite(result["dps"]) and isinstance(result["casts"], list):
                    return result
            elif run.returncode == 1 and result["dps"] is None and result["casts"] == []:
                if isinstance(error["code"], str) and isinstance(error["message"], str):
                    return result
        except (KeyError, TypeError, ValueError):
            pass
        raise ValueError(f"{cls} L{level}: exit {run.returncode}: {run.stdout.strip() or run.stderr.strip()}")


def require(condition, message):
    if not condition:
        raise ValueError(message)


def count(result, spell, metric="casts"):
    return sum(action[metric] for action in result["casts"] if action["spell_id"] == spell)


def positive(result, spell):
    require(result["error"] is None, f"unexpected refusal for {spell}: {result['error']}")
    require(result["dps"] > 0 and count(result, spell) > 0, f"no damage or casts for {spell}")
    return result["dps"]


def rank_gating(sim):
    cases = [
        (14, 837, sim(14, spell=837)),
        (20, 7322, sim(20, spell=7322, known_spells=[7322])),
        (20, 3140, sim(20, spell=3140, known_spells=[3140])),
        (14, 6222, sim(14, "warlock", spell=6222)),
    ]
    samples = []
    for level, spell, result in cases:
        samples.append(f"L{level} {spell}: {positive(result, spell):.3f} DPS / {count(result, spell)} casts")
    overlevel = sim(20, spell=8406)
    require(overlevel["error"] is None, f"unexpected overlevel refusal: {overlevel['error']}")
    require(count(overlevel, 8406) == 0, "overlevel Frostbolt 8406 was cast")
    samples.append(f"L20 8406: {count(overlevel, 8406)} casts")
    return "; ".join(samples), "PASS", "The engine may select a lower trained rank."


def level_scaling(sim):
    low = positive(sim(20, spell=7322, target_level=20, known_spells=[7322]), 7322)
    high = positive(sim(60, spell=7322, target_level=20, known_spells=[7322]), 7322)
    trainer = positive(sim(60, spell=10181, known_spells=[10181]), 10181)
    require(0.8 <= high / low <= 1.2, f"same-rank L60/L20 DPS ratio {high / low:.3f} outside 0.8–1.2")
    require(trainer > 3 * high, f"trainer-rank DPS {trainer:.3f} did not exceed 3× same-rank DPS")
    return f"{low:.3f} → {high:.3f} DPS; trainer {trainer:.3f}", "PASS", "Same rank uses a fixed L20 target."


def precision(sim):
    controls = []
    for spell, metric in [(5143, 7268), (2136, 2136), (205, 205)]:
        for gap, expected in [(0, [4, 2, 1, 1]), (3, [17, 15, 13, 11])]:
            rates = []
            for rank, want in enumerate(expected):
                result = sim(
                    12, spell=spell, target_level=12 + gap, iterations=20_000, fight_length=4,
                    talents=[{"tree": "Frost", "talent": "Precision", "id": 105778, "ranks": rank}],
                )
                positive(result, spell)
                rolls = count(result, metric)
                require(rolls >= 20_000, f"not enough {metric} rolls: {rolls}")
                rate = 100 * count(result, metric, "misses") / rolls
                require(abs(rate - want) < 0.6, f"{metric}/+{gap}/rank {rank}: {rate:.2f}% vs {want}%")
                rates.append(f"{rate:.2f}")
            controls.append(f"{metric} +{gap}: {'/'.join(rates)}%")
    physical = []
    for rank in range(4):
        result = sim(
            12, known_spells=[], target_level=15, iterations=1000, fight_length=4,
            talents=[{"tree": "Frost", "talent": "Precision", "id": 105778, "ranks": rank}],
        )
        require(result["error"] is None and count(result, 0) > 0, "physical control did not swing")
        physical.append(tuple(count(result, 0, metric) for metric in ("casts", "hits", "crits", "misses")))
    require(len(set(physical)) == 1, f"Precision changed physical rolls: {physical}")
    controls.append(f"physical unchanged ({physical[0][3]}/{physical[0][0]} misses)")
    return "; ".join(controls), "PASS", "1% spell miss floor at the player's level."


def improved_corruption(sim):
    base = sim(14, "warlock", spell=6222, talents_string="000")
    improved = sim(14, "warlock", spell=6222, talents_string="005")
    ratio = positive(improved, 6222) / positive(base, 6222)
    require(math.isclose(ratio, 1.10, abs_tol=0.002), f"Corruption DPS ratio {ratio:.6f} != 1.10")
    require(count(base, 6222) == count(improved, 6222) == 100, "expected one cast per iteration")
    return f"{base['dps']:.6f} → {improved['dps']:.6f} DPS", "PASS", f"{ratio:.2f}× at 100 casts each."


def named_refusals(sim):
    cases = [
        ("warlock", 40, 6222, "-035500320121", "Decimation"),
        ("warlock", 40, 6222, "-0355003201201", "Fel Domination"),
        ("warlock", 40, 6222, "-03550032012001", "Demonic Brand"),
        ("warlock", 40, 6222, "-035500320120001", "Improved Felhunter"),
        ("warlock", 40, 6222, "-03550032012000001", "Demonic Knowledge"),
    ]
    refused = []
    accepted = []
    for cls, level, spell, raw, talent in cases:
        result = sim(level, cls, spell=spell, talents_string=raw)
        if result["error"] is None:
            accepted.append(talent)
        else:
            require(result["error"]["code"] == "unsupported_talents"
                    and talent in result["error"]["message"], f"{talent}: {result['error']}")
            refused.append(talent)
    require(not accepted, f"Accepted unsupported talents: {', '.join(accepted)}")
    return ", ".join(refused), "PASS", "The CLI refused every case by name."


def illegal_builds(sim):
    cases = [
        ("mage", 12, "--05", "budget"),
        ("mage", 20, "--0001", "Ice Shards: tier 2"),
        ("mage", 30, "--0535000320200001", "Fingers of Frost requires Ice Lance at rank 1"),
        ("mage", 14, "--004", "Precision has 4 ranks, maximum is 3"),
        ("priest", 20, "50200001", "Priest Discipline tier 3 gate"),
    ]
    messages = []
    for cls, level, raw, reason in cases:
        error = sim(level, cls, talents_string=raw)["error"]
        require(error is not None and error["code"] == "talents" and reason in error["message"],
                f"{cls} L{level} {raw!r}: expected {reason}, got {error}")
        messages.append(error["message"])
    return "; ".join(messages), "PASS", "Every illegal request failed before simulation."


def slot_a(sim):
    rows = [{"tree": "Frost", "talent": "Improved Frostbolt", "id": 105779, "ranks": 5}]
    samples = []
    for level, spell in [(20, 7322), (40, 8407)]:
        result = sim(level, spell=spell, known_spells=[spell], talents=rows)
        bare = sim(level, spell=spell, known_spells=[spell])
        dps = positive(result, spell)
        positive(bare, spell)
        require(count(result, spell) > count(bare, spell), f"L{level} talent did not increase casts")
        samples.append(f"L{level} {spell}: {dps:.3f} DPS / {count(result, spell)} casts (bare {count(bare, spell)})")
    return "; ".join(samples), "PASS", "Public synthetic rows; no private Slot A data."


def levelling_target(sim):
    default = sim(20, spell=7322, known_spells=[116, 205, 837, 7322])
    explicit = sim(20, spell=7322, known_spells=[116, 205, 837, 7322], target_level=20, fight_length=30)
    shorter = sim(20, spell=7322, known_spells=[116, 205, 837, 7322], fight_length=15)
    lower_book = sim(20, spell=7322, known_spells=[116, 205, 837])
    melee = sim(20, "warrior", known_spells=[])
    positive(default, 7322)
    positive(shorter, 7322)
    positive(lower_book, 837)
    require(default == explicit, "default encounter differs from explicit L20 / 30s")
    require(count(default, 7322) == 1100 and count(shorter, 7322) < 1100, "unexpected 30s/15s cast counts")
    require(count(lower_book, 7322) == 0, "explicit lower spellbook allowed Frostbolt 7322")
    # Unlike Frostbolt, the seeded physical attack is sensitive to target armor.
    armor_probe = positive(melee, 0)
    require(math.isclose(armor_probe, 5.740922, abs_tol=0.001), f"L20 baseline armor control: {armor_probe:.6f} DPS")
    with Path(__file__).with_name("fixturesB.tsv").open(newline="") as reference:
        trial = next(row for row in csv.DictReader(reference, delimiter="\t") if row["case"] == "trained7322")
    require(math.isclose(default["dps"], float(trial["DPS"]), abs_tol=0.001), "trained Frostbolt differs from the recorded Rust trial")
    return (f"L20 / 30s: {default['dps']:.3f} DPS / 1100 casts; melee {armor_probe:.3f} DPS",
            "PASS", "Armor-sensitive control for 852 armor; lower book and shorter duration change the result.")


def corruption_refresh(sim):
    refresh = {
        "castSpell": {"spellId": {"spellId": 6222}},
        "condition": {"cmp": {
            "op": "OpGt",
            "lhs": {"dotPercentIncrease": {"spellId": {"spellId": 6222}}},
            "rhs": {"const": {"val": "15%"}},
        }},
    }
    result = sim(14, "warlock", talents_string="005", iterations=1, fight_length=8,
                 rotation=[{"action": refresh}])
    dps = positive(result, 6222)
    casts = count(result, 6222)
    require(casts == 1, f"Corruption was recast {casts - 1} times with nothing to gain")
    require(math.isclose(dps * 8, 28.6, abs_tol=0.001), f"{dps * 8:.3f} damage by 8s, not two 14.3 ticks")
    return (f"{dps * 8:.1f} damage by 8s / {casts} cast", "PASS",
            "The Power Infusion half is a forever-sim unit test: requests carry no raid buffs.")


def swinging_target(sim):
    samples = []
    for level, revenge, low, high in [(20, 6572, 20, 30), (60, 11601, 300, 400)]:
        swing = {"min_damage": low, "max_damage": high, "speed": 2}
        rotation = [cast(71)["rotation"][0], cast(revenge)["rotation"][0]]
        gear = [18832, 17106] if level == 60 else []
        still, swung = (
            sim(level, "warrior", spec="protection", gear=gear, rotation=rotation, fight_length=60, **target)
            for target in ({"targets": 1}, {"target_swing": swing})
        )
        positive(still, 0)
        positive(swung, revenge)
        require(still["dtps"] == 0 and count(still, revenge) == 0, "a still target was fought as a swinging one")
        require(0 < swung["dtps"] < (low + high) / 2 / 2, f"L{level}: {swung['dtps']} damage taken a second")
        samples.append(f"L{level}: {swung['dtps']:.2f} DTPS / {swung['tps']:.2f} TPS / {count(swung, revenge)} Revenge")
    plain = sim(20, "warrior")
    require(set(plain) == {"dps", "error", "casts"}, f"a request without targets gained fields: {sorted(plain)}")
    return "; ".join(samples), "PASS", "The caller supplies the swing; without it Revenge never casts."


def levelling_rotations(sim):
    cases = [
        ("mage", "frost", "--0533", {"execute_phase": True}, {2137, 7322}),
        ("warlock", "affliction", "2502", {}, {1014, 1094, 6222}),
    ]
    observed = []
    for cls, spec, build, options, expected in cases:
        result = sim(
            20, cls, spec=spec, rotation="levelling", talents_string=build,
            fight_length=30, iterations=1, seed=42, **options,
        )
        require(result["error"] is None, f"L20 {spec}: {result['error']}")
        spells = {action["spell_id"] for action in result["casts"]}
        require(spells == expected, f"L20 {spec}: expected casts {sorted(expected)}, got {sorted(spells)}")
        observed.append(f"{spec}: {', '.join(map(str, sorted(spells)))}")
    return "; ".join(observed), "PASS", "Only the expected level 20 spell ranks were cast."


FIXTURES = [
    ("1. Rank gating", "837 / 1100, 7322 / 1100, 8406 / 0, 3140 / 800, 6222 / 100", rank_gating),
    ("2. Level scaling", "29.584 → 29.653 DPS; trainer 149.182", level_scaling),
    ("3. Precision (105778)", "+0/2/4/6 pp spell hit; physical unchanged; same-level miss floor 1%", precision),
    ("4. Improved Corruption (105924)", "1.993333 → 2.192667 DPS (1.10×)", improved_corruption),
    ("5. Named unsupported refusals", "Decimation, Fel Domination, Demonic Brand, Improved Felhunter, Demonic Knowledge refused", named_refusals),
    ("6. Synthetic Slot A L20/L40", "No public Slot A numeric oracle", slot_a),
    ("7. Levelling target", "L20 target, 852 armor, 30s, trained Frostbolt book", levelling_target),
    ("8. Illegal builds", "Budget, tier, prerequisite, rank and Priest Discipline gate enforced", illegal_builds),
    ("9. Corruption refresh (6222)", "28.6 damage by 8s / 1 cast", corruption_refresh),
    ("10. Swinging target", "No fork oracle: the fork's levelling request has no enemy swing", swinging_target),
    ("11. Levelling rotations", "Frostbolt and Fire Blast; Corruption, Bane of Agony and Immolate", levelling_rotations),
]

SMOKE = [
    ("warrior", None), ("paladin", None), ("hunter", None), ("rogue", None),
    ("priest", 598), ("shaman", 548), ("mage", 7322), ("warlock", 6222), ("druid", 5178),
]


def table_row(*cells):
    print("| " + " | ".join(str(value).replace("|", "\\|").replace("\n", " ") for value in cells) + " |")


def acceptance(sim):
    table_row("Fixture", "Fork oracle", "MythicSim", "Status", "Notes")
    table_row("---", "---", "---", "---", "---")
    failed = False
    for label, fork, fixture in FIXTURES:
        try:
            observed, status, notes = fixture(sim)
        except (KeyError, OSError, ValueError, StopIteration, subprocess.TimeoutExpired) as error:
            observed, status, notes = "—", "FAIL", str(error)
        table_row(label, fork, observed, status, notes)
        failed |= status == "FAIL"
    return int(failed)


def smoke(sim):
    table_row("Class", "Level", "Spell", "DPS", "Casts", "Status")
    table_row("---", "---", "---", "---", "---", "---")
    failed = False
    for cls, spell in SMOKE:
        try:
            result = sim(20, cls, known_spells=[spell] if spell else [], spell=spell)
            dps = positive(result, spell or 0)
            table_row(cls.title(), 20, spell or "auto", f"{dps:.3f}", count(result, spell or 0), "PASS")
        except (KeyError, OSError, ValueError, subprocess.TimeoutExpired) as error:
            table_row(cls.title(), 20, spell or "auto", "—", "—", f"FAIL: {error}")
            failed = True
    return int(failed)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--bin", type=Path, required=True, help="path to built forever-sim executable")
    parser.add_argument("--smoke-classes", action="store_true", help="run one L20 request per class")
    args = parser.parse_args()
    sim = Sim(args.bin.resolve())
    return smoke(sim) if args.smoke_classes else acceptance(sim)


if __name__ == "__main__":
    raise SystemExit(main())
