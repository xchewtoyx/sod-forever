package core

import (
	"slices"
	"strings"
	"testing"

	"github.com/wowsims/sod/sim/core/proto"
	"github.com/wowsims/sod/ui/core/talents/trees"
	"google.golang.org/protobuf/reflect/protoreflect"
)

func TestForeverTalentLayouts(t *testing.T) {
	classes := []protoreflect.ProtoMessage{
		&proto.WarriorTalents{}, &proto.PaladinTalents{}, &proto.HunterTalents{},
		&proto.RogueTalents{}, &proto.PriestTalents{}, &proto.ShamanTalents{},
		&proto.MageTalents{}, &proto.WarlockTalents{}, &proto.DruidTalents{},
	}
	for _, msg := range classes {
		data := msg.ProtoReflect()
		class := strings.TrimSuffix(string(data.Descriptor().Name()), "Talents")
		layout := trees.ForClass(class)
		fields := data.Descriptor().Fields()
		seen := map[string]bool{}
		if len(layout) != 3 {
			t.Fatal(class, "missing tree")
		}
		for i, tree := range layout {
			for j, talent := range tree.Talents {
				field := fields.ByJSONName(talent.FieldName)
				if field == nil || seen[talent.FieldName] || (field.Kind() == protoreflect.BoolKind) != (talent.MaxPoints == 1) {
					t.Fatal(class, talent)
				}
				seen[talent.FieldName] = true
				for rank := 1; rank <= talent.MaxPoints; rank++ {
					value := strings.Repeat("-", i) + strings.Repeat("0", j) + string(rune('0'+rank))
					FillTalentsProto(data, value)
					if !data.Has(field) || field.Kind() == protoreflect.Int32Kind && data.Get(field).Int() != int64(rank) {
						t.Fatal(class, talent, value)
					}
					data.Clear(field)
					player := &proto.Player{Class: proto.Class(proto.Class_value["Class"+class]), TalentsString: value}
					req := &proto.RaidSimRequest{Raid: &proto.Raid{Parties: []*proto.Party{{Players: []*proto.Player{player}}}}}
					_, err := validateTalents(req)
					if talent.Status == "not modelled" {
						if err == nil || !strings.Contains(err.Error(), talent.Name) {
							t.Fatal(class, talent, err)
						}
						req.AllowUnmodelled = true
						missing, err := validateTalents(req)
						if err != nil || !slices.Equal(missing, []string{talent.Name}) {
							t.Fatal(class, talent, missing, err)
						}
					} else if err != nil || talent.Status != "modelled" && talent.Status != "no sim effect" {
						t.Fatal(class, talent, err)
					}
				}
			}
		}
		if len(seen) != fields.Len() {
			t.Fatal(class, "unmapped proto field")
		}
		t.Logf("%s: %d fields", class, len(seen))
	}
}

func TestForeverTalentWireNumbers(t *testing.T) {
	m := &proto.MageTalents{}
	FillTalentsProto(m.ProtoReflect(), "0502001--05")
	if m.ImprovedArcaneMissiles != 5 || m.ArcaneSubtlety != 2 || m.MissileBarrage != 1 || m.ImprovedFrostbolt != 5 {
		t.Fatal(m)
	}
	desc := m.ProtoReflect().Descriptor()
	if desc.Fields().ByName("arcane_subtlety").Number() != 1 || !desc.ReservedRanges().Has(2) || desc.Fields().ByName("missile_barrage").Number() <= 49 {
		t.Fatal("mage wire numbers changed")
	}
	// The spell called Lightning Mastery in Forever has the former Elemental Mastery ID.
	s := &proto.ShamanTalents{}
	FillTalentsProto(s.ProtoReflect(), "0000300000000001")
	if s.LightningMastery != 3 || !s.ElementalMastery {
		t.Fatal(s)
	}
}
