package cmd

import (
	"bytes"
	"encoding/json"
	"slices"
	"strings"
	"testing"

	"github.com/wowsims/sod/sim"
	"github.com/wowsims/sod/sim/core"
	"github.com/wowsims/sod/sim/core/proto"
	"google.golang.org/protobuf/encoding/protojson"
)

func TestForeverTalentOrder(t *testing.T) {
	player := &proto.Player{Class: proto.Class_ClassPaladin, TalentsString: "01"}
	raid := &proto.Raid{Parties: []*proto.Party{{Players: []*proto.Player{player}}}}
	var out bytes.Buffer
	reportTalentOrder(&out, raid)
	if !strings.Contains(out.String(), `Forever Paladin "01" = Divine Strength 1`) || !strings.Contains(out.String(), "SoD") {
		t.Fatal(out.String())
	}
	out.Reset()
	if err := convertTargets(strings.NewReader(`{"class":"Paladin","slots":[{"target":[{"talent":"Divine Intellect","ranks":1}]}]}`), &out); err != nil {
		t.Fatal(err)
	}
	if !strings.Contains(out.String(), `"talentsString":"-1"`) {
		t.Fatal(out.String())
	}
}

func TestForeverTargets(t *testing.T) {
	input := `{"class":"Mage","slots":[
 {"slot":"A","target":[{"tree":"Arcane","talent":"Old Label","id":105809,"ranks":1},{"tree":"Frost","talent":"Improved Frostbolt","id":-1,"ranks":5}]},
 {"slot":"B","target":[{"tree":"Arcane","talent":"Improved Channeling","ranks":2}]}]}`
	var buf bytes.Buffer
	if err := convertTargets(strings.NewReader(input), &buf); err != nil {
		t.Fatal(err)
	}
	t.Log(buf.String())
	var slots []convertedSlot
	if err := json.Unmarshal(buf.Bytes(), &slots); err != nil || len(slots) != 2 || slots[0].TalentsString != "0000001--05" || !slices.Equal(slots[0].Unmodelled, []string{"Missile Barrage"}) || slots[1].TalentsString != "02" || len(slots[1].Unmodelled) != 0 {
		t.Fatal(slots, err)
	}
	for _, row := range []string{`{"id":-1}`, `{"id":105779,"ranks":6}`, `{"id":105779,"ranks":2},{"id":105779,"ranks":1}`} {
		if convertTargets(strings.NewReader(`{"class":"Mage","slots":[{"target":[`+row+`]}]}`), &buf) == nil {
			t.Fatal("accepted", row)
		}
	}
}

func TestForeverTalentRefusal(t *testing.T) {
	sim.RegisterAll()
	req := &proto.RaidSimRequest{}
	if err := protojson.Unmarshal([]byte(`{"raid":{"parties":[{"players":[{"class":"ClassMage","race":"RaceHuman","level":20,"mage":{"options":{}},"rotation":{"type":"TypeAPL","priorityList":[{"action":{"castSpell":{"spellId":{"spellId":3140}}}}]}}]}]},"simOptions":{"iterations":3,"randomSeed":42}}`), req); err != nil {
		t.Fatal(err)
	}
	if err := applyLevelling(req, "levelling"); err != nil {
		t.Fatal(err)
	}
	p := req.Raid.Parties[0].Players[0]
	for _, run := range []func(*proto.RaidSimRequest) *proto.RaidSimResult{core.RunRaidSim, core.RunRaidSimConcurrent} {
		req.AllowUnmodelled = false
		p.TalentsString = "0000001"
		if r := run(req); !strings.Contains(r.GetError().GetMessage(), "Missile Barrage") || r.RaidMetrics != nil {
			t.Fatal(r)
		}
		req.AllowUnmodelled = true
		if r := run(req); r.Error != nil || r.IterationsDone != 3 || !slices.Equal(r.UnmodelledTalents, []string{"Missile Barrage"}) {
			t.Fatal(r)
		}
		p.TalentsString = "9"
		if r := run(req); r.Error == nil {
			t.Fatal("invalid rank was allowed")
		}
		req.AllowUnmodelled = false
		p.TalentsString = "02--05"
		if r := run(req); r.Error != nil || len(r.UnmodelledTalents) > 0 || r.IterationsDone != 3 {
			t.Fatal(r.Error)
		}
	}
}

func TestForeverPrecisionLevelling(t *testing.T) {
	sim.RegisterAll()
	req := &proto.RaidSimRequest{}
	if err := protojson.Unmarshal([]byte(`{
		"raid":{"parties":[{"players":[{
			"class":"ClassMage","race":"RaceHuman","level":12,"mage":{"options":{}},
			"talentsString":"--003",
			"rotation":{"type":"TypeAPL","priorityList":[{"action":{"castSpell":{"spellId":{"spellId":5143}}}}]}
		}]}]},
		"simOptions":{"iterations":3,"randomSeed":42}
	}`), req); err != nil {
		t.Fatal(err)
	}
	if err := applyLevelling(req, "levelling"); err != nil {
		t.Fatal(err)
	}
	if r := core.RunRaidSimConcurrent(req); r.Error != nil || len(r.UnmodelledTalents) != 0 || r.IterationsDone != 3 || r.GetRaidMetrics().GetDps().GetAvg() <= 0 {
		t.Fatal(r)
	}
	// Spend one of the three points on Frost Warding instead.
	req.Raid.Parties[0].Players[0].TalentsString = "--102"
	if r := core.RunRaidSimConcurrent(req); !strings.Contains(r.GetError().GetMessage(), "unmodelled talents: Frost Warding (") || r.IterationsDone != 0 {
		t.Fatal(r)
	}
}

func TestForeverBloodFrenzyWithoutRage(t *testing.T) {
	sim.RegisterAll()
	req := &proto.RaidSimRequest{}
	if err := protojson.Unmarshal([]byte(`{
   "allowUnmodelled":true,
   "raid":{"parties":[{"players":[{
     "class":"ClassDruid","race":"RaceNightElf","level":60,"balanceDruid":{"options":{}},
     "talentsString":"-00000000000002",
     "rotation":{"type":"TypeAPL","priorityList":[{"action":{"castSpell":{"spellId":{"spellId":5178}}}}]}
   }]}]},
   "simOptions":{"iterations":2,"randomSeed":42}
 }`), req); err != nil {
		t.Fatal(err)
	}
	if err := applyLevelling(req, "levelling"); err != nil {
		t.Fatal(err)
	}
	if r := core.RunRaidSimConcurrent(req); r.Error != nil || r.IterationsDone != 2 || !slices.Equal(r.UnmodelledTalents, []string{"Blood Frenzy"}) {
		t.Fatal(r.Error, r.UnmodelledTalents)
	}
}
