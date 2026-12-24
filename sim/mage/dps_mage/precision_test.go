package dps_mage

import (
	"fmt"
	"math"
	"testing"

	"github.com/wowsims/sod/sim/core"
	"github.com/wowsims/sod/sim/core/proto"
	"github.com/wowsims/sod/sim/core/stats"
)

func TestForeverPrecision(t *testing.T) {
	for rank, wantHit := range []float64{0, .02, .04, .06} {
		t.Run(fmt.Sprintf("rank%d", rank), func(t *testing.T) {
			player := &proto.Player{
				Class:         proto.Class_ClassMage,
				Race:          proto.Race_RaceHuman,
				Level:         12,
				Equipment:     &proto.EquipmentSpec{},
				Spec:          &proto.Player_Mage{Mage: &proto.Mage{Options: &proto.Mage_Options{}}},
				TalentsString: fmt.Sprintf("--00%d", rank),
			}
			raid := core.SinglePlayerRaidProto(player, nil, nil, nil)
			env, _, _ := core.NewEnvironment(raid, &proto.Encounter{
				Duration: 30, Targets: []*proto.Target{{Level: 15}, {Level: 12}},
			}, false)
			mage := env.Raid.Parties[0].Players[0].(*DPSMage)
			if mage.Talents.ElementalPrecision != int32(rank) {
				t.Fatalf("decoded %s as %v", player.TalentsString, mage.Talents)
			}
			if mage.GetStat(stats.MeleeHit) != 0 || mage.PseudoStats.SchoolBonusHitChance[stats.SchoolIndexPhysical] != 0 {
				t.Error("Precision changed physical hit")
			}

			// Probe the other schools and check a mixed spell gets just one bonus.
			for _, school := range []core.SpellSchool{
				core.SpellSchoolHoly, core.SpellSchoolNature, core.SpellSchoolShadow,
				core.SpellSchoolFire | core.SpellSchoolFrost,
			} {
				probe := core.Spell{Unit: &mage.Unit, SchoolIndex: school.GetSchoolIndex(), SchoolBaseIndices: school.GetBaseIndices()}
				if got := probe.SpellHitChance(env.GetTargetUnit(0)); got != wantHit {
					t.Errorf("school %d bonus hit = %g, want %g", school, got, wantHit)
				}
			}

			// Arcane Missiles rolls hit on each missile, not on the channel.
			for name, spell := range map[string]*core.Spell{
				"Arcane Missiles": mage.ArcaneMissilesTickSpell[1],
				"Fire Blast":      mage.FireBlast[1],
				"Frostbolt":       mage.Frostbolt[2],
			} {
				if got := spell.SpellHitChance(env.GetTargetUnit(0)); got != wantHit {
					t.Errorf("%s bonus hit = %g, want %g", name, got, wantHit)
				}
				// The +3 target exposes the whole bonus. Same-level misses stop at 1%.
				for i, wantMiss := range []float64{.17 - wantHit, max(.01, .04-wantHit)} {
					target := env.GetTargetUnit(int32(i))
					table := mage.AttackTables[target.UnitIndex][spell.CastType]
					if got := spell.SpellChanceToMiss(table); math.Abs(got-wantMiss) > 1e-9 {
						t.Errorf("%s vs level %d miss = %g, want %g", name, target.Level, got, wantMiss)
					}
				}
			}
		})
	}
}
