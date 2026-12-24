package cmd

import (
	"fmt"
	"testing"

	"github.com/wowsims/sod/sim"
	"github.com/wowsims/sod/sim/core"
	"github.com/wowsims/sod/sim/core/proto"
	"github.com/wowsims/sod/sim/core/simsignals"
	"github.com/wowsims/sod/sim/core/stats"
	"google.golang.org/protobuf/encoding/protojson"
)

func TestLevellingRanks(t *testing.T) {
	sim.RegisterAll()
	for _, tc := range []struct {
		class, spec, race                    string
		learned, future, item, distance, tag int
	}{
		{"Mage", "mage", "Human", 3140, 8400, 0, 0, 0},
		{"Rogue", "rogue", "Human", 1758, 1759, 727, 0, 0},
		{"Warlock", "warlock", "Human", 1088, 1106, 0, 0, 0},
		{"Hunter", "hunter", "Troll", 14282, 14283, 3036, 20, 0},
		{"Priest", "shadowPriest", "Human", 598, 984, 0, 0, 0},
		{"Paladin", "retributionPaladin", "Human", 20288, 20289, 1009, 0, 0},
		{"Shaman", "elementalShaman", "Orc", 915, 943, 0, 0, 0},
		{"Druid", "balanceDruid", "NightElf", 5178, 5179, 0, 0, 0},
		{"Warrior", "warrior", "Human", 285, 1608, 727, 0, 1},
	} {
		t.Run(tc.class, func(t *testing.T) {
			p := &proto.Player{}
			data := fmt.Sprintf(`{"class":"Class%s","%s":{"options":{}},"race":"Race%s","distanceFromTarget":%d,
   "equipment":{"items":[{"id":%d}]},"rotation":{"type":"TypeAPL","priorityList":[
   {"action":{"castSpell":{"spellId":{"spellId":%d,"tag":%d}}}},
   {"action":{"castSpell":{"spellId":{"spellId":%d,"tag":%d}}}}]}}`, tc.class, tc.spec, tc.race, tc.distance, tc.item, tc.future, tc.tag, tc.learned, tc.tag)
			if err := protojson.Unmarshal([]byte(data), p); err != nil {
				t.Fatal(err)
			}
			if p.GetWarrior() != nil {
				p.GetWarrior().Options.StartingRage = 100
			}
			req := &proto.RaidSimRequest{Raid: &proto.Raid{TargetDummies: 1, Parties: []*proto.Party{{Players: []*proto.Player{p}}}}, SimOptions: &proto.SimOptions{Iterations: 1, RandomSeed: 42}}
			for p.Level = 10; p.Level <= 60; p.Level++ {
				if err := applyLevelling(req, "levelling"); err != nil {
					t.Fatal(err)
				}
				base := core.ClassBaseStats[p.Class][int(p.Level)]
				caster := p.Class != proto.Class_ClassWarrior && p.Class != proto.Class_ClassRogue
				if min(base[stats.Health], base[stats.Strength], base[stats.Agility], base[stats.Intellect], base[stats.Stamina], base[stats.Spirit], core.CritPerAgiAtLevel[p.Class][int(p.Level)]) <= 0 ||
					caster && min(base[stats.Mana], core.CritPerIntAtLevel[p.Class][int(p.Level)]) <= 0 {
					t.Fatalf("missing stats at %d", p.Level)
				}
				env := core.NewSim(req, simsignals.CreateSignals())
				env.Reset()
				for _, s := range env.Raid.AllPlayerUnits[0].Spellbook {
					if s.RequiredLevel == 0 {
						continue
					}
					// Exercise both cast paths as if each rank required one more level.
					probe := *s
					probe.RequiredLevel = max(probe.RequiredLevel, int(p.Level)+1)
					if probe.CanCast(env, s.Unit.CurrentTarget) || probe.Cast(env, s.Unit.CurrentTarget) {
						t.Fatalf("available too early: %v at %d", s.ActionID, p.Level)
					}
				}
			}
			p.Level = 20
			if err := applyLevelling(req, "levelling"); err != nil {
				t.Fatal(err)
			}
			res := core.RunRaidSim(req)
			if res.Error != nil {
				t.Fatal(res.Error)
			}
			if len(res.RaidMetrics.Parties[0].Players) != 1 || !p.Rotation.StrictSpellRanks {
				t.Fatal("expected a solo fight with strict rank lookup")
			}
			casts := map[int]int32{}
			for _, a := range res.RaidMetrics.Parties[0].Players[0].Actions {
				// Exclude the Warrior queue action.
				if a.Id.Tag != 0 {
					continue
				}
				for _, target := range a.Targets {
					casts[int(a.Id.GetSpellId())] += target.Casts
				}
			}
			t.Logf("level 20: %d casts=%d, %d casts=%d", tc.learned, casts[tc.learned], tc.future, casts[tc.future])
			if casts[tc.learned] == 0 || casts[tc.future] != 0 {
				t.Fatal(casts)
			}
		})
	}
}

func TestLevellingPreset(t *testing.T) {
	item := &proto.ItemSpec{Rune: int32(proto.MageRune_RuneBeltFrostfireBolt)}
	p := &proto.Player{Class: proto.Class_ClassMage, Level: 39, Equipment: &proto.EquipmentSpec{Items: []*proto.ItemSpec{item}}, Consumes: &proto.Consumes{}}
	req := &proto.RaidSimRequest{Raid: &proto.Raid{Buffs: &proto.RaidBuffs{}, Parties: []*proto.Party{{Players: []*proto.Player{p}}}}, SimOptions: &proto.SimOptions{Iterations: 1}}
	if applyLevelling(req, "levelling") == nil {
		t.Fatal("early rune")
	}
	p.ItemSwap, p.Equipment = &proto.ItemSwap{Items: p.Equipment.Items}, nil
	for _, enabled := range []bool{true, false} {
		p.EnableItemSwap = enabled
		if err := applyLevelling(req, "levelling"); (err != nil) != enabled {
			t.Fatalf("swap enabled=%v, got %v", enabled, err)
		}
	}
	p.Level, p.Equipment = 40, &proto.EquipmentSpec{Items: p.ItemSwap.Items}
	for name, want := range map[string]int32{"levelling": 40, "levelling+2": 42} {
		if err := applyLevelling(req, name); err != nil {
			t.Fatal(err)
		}
		target := req.Encounter.Targets[0]
		table := core.NewAttackTable(&core.Unit{Level: 40}, &core.NewTarget(target, 0).Unit, nil)
		if req.Encounter.Duration != 30 || target.Level != want || target.Stats[stats.Armor] != map[int32]float64{40: 1964, 42: 2246}[want] || table.BaseSpellMissChance != map[int32]float64{40: .04, 42: .06}[want] || p.Consumes != nil || req.Raid.Buffs != nil {
			t.Fatal(name)
		}
	}
}
