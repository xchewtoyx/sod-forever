package dps

import (
	"fmt"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/wowsims/sod/sim/core"
	"github.com/wowsims/sod/sim/core/proto"
	"github.com/wowsims/sod/sim/core/simsignals"
	"github.com/wowsims/sod/sim/core/stats"
)

func corruptionRequest(level int32, talents string) *proto.RaidSimRequest {
	player := &proto.Player{
		Name:          "Warlock",
		Class:         proto.Class_ClassWarlock,
		Race:          proto.Race_RaceUndead,
		Rotation:      &proto.APLRotation{Type: proto.APLRotation_TypeAPL},
		Equipment:     &proto.EquipmentSpec{},
		Level:         level,
		TalentsString: talents,
		Spec:          &proto.Player_Warlock{Warlock: &proto.Warlock{Options: &proto.WarlockOptions{}}},
	}
	return &proto.RaidSimRequest{
		Raid:       core.SinglePlayerRaidProto(player, nil, nil, nil),
		Encounter:  &proto.Encounter{Duration: 24, Targets: []*proto.Target{{Level: level}}},
		SimOptions: &proto.SimOptions{Iterations: 1, RandomSeed: 42, IsTest: true},
	}
}

func corruptionSim(level int32, talents string) (*core.Simulation, *DpsWarlock) {
	sim := core.NewSim(corruptionRequest(level, talents), simsignals.CreateSignals())
	sim.Reset()
	return sim, sim.Raid.Parties[0].Players[0].(*DpsWarlock)
}

func checkTick(t *testing.T, label string, got, want float64) {
	t.Helper()
	if !core.WithinToleranceFloat64(want, got, 1e-8) {
		t.Errorf("%s = %g, want %g", label, got, want)
	}
}

func TestForeverCorruption(t *testing.T) {
	for rank, multiplier := range []float64{1, 1.02, 1.04, 1.06, 1.08, 1.10} {
		t.Run(fmt.Sprintf("rank%d", rank), func(t *testing.T) {
			sim, w := corruptionSim(14, fmt.Sprintf("00%d", rank))
			spell := w.Corruption[1]
			target := w.CurrentTarget
			dot := spell.Dot(target)
			cast := time.Duration(2000-400*rank) * time.Millisecond
			if spell.SpellID != 6222 || spell.DefaultCast.CastTime != cast || int(w.Talents.ImprovedCorruption) != rank {
				t.Fatalf("got %v with cast %v and talents %v", spell, spell.DefaultCast.CastTime, w.Talents)
			}
			immolate := w.Immolate[1].Dot(target)
			immolate.Apply(sim)
			checkTick(t, "Immolate", immolate.Spell.ExpectedTickDamageFromCurrentSnapshot(sim, target), 8)
			want := 13 * multiplier
			checkTick(t, "prediction", spell.ExpectedTickDamage(sim, target), want)
			if !spell.Cast(sim, target) || dot.IsActive() != (rank == 5) {
				t.Fatal("unexpected cast or application time")
			}
			var damage float64
			var ticks int
			for !sim.Step() {
				total := spell.SpellMetrics[0].TotalDamage
				if total != damage {
					ticks++
					if expected := cast + time.Duration(ticks)*3*time.Second; sim.CurrentTime != expected {
						t.Errorf("tick %d at %v, want %v", ticks, sim.CurrentTime, expected)
					}
					checkTick(t, "tick", total-damage, want)
					checkTick(t, "snapshot", spell.ExpectedTickDamageFromCurrentSnapshot(sim, target), want)
					damage = total
				}
			}
			if ticks != 5 || dot.IsActive() {
				t.Fatalf("ticks=%d active=%v", ticks, dot.IsActive())
			}
			checkTick(t, "Immolate total", immolate.Spell.SpellMetrics[0].TotalDamage, 40)
			t.Logf("6222 cast=%v ticks=%d damage=%.2f ratio=%.2f", cast, ticks, damage, damage/65)
		})
	}
}

func TestForeverCorruptionSpellRanks(t *testing.T) {
	for rank, r := range []struct {
		level, id, ticks int32
		base             float64
	}{
		{10, 172, 4, 10}, {14, 6222, 5, 13}, {24, 6223, 6, 22}, {34, 7648, 6, 28},
		{44, 11671, 6, 40}, {54, 11672, 6, 57}, {60, 25311, 6, 73},
	} {
		if rank > 0 {
			_, before := corruptionSim(r.level-1, "")
			if len(before.Corruption) != rank {
				t.Fatalf("level %d has %d ranks", r.level-1, len(before.Corruption))
			}
		}
		sim, w := corruptionSim(r.level, "")
		spell := w.Corruption[rank]
		target := w.CurrentTarget
		dot := spell.Dot(target)
		if spell.SpellID != r.id || dot.NumberOfTicks != r.ticks || dot.TickLength != 3*time.Second {
			t.Fatalf("rank %d: %v, %d ticks of %v", rank+1, spell, dot.NumberOfTicks, dot.TickLength)
		}
		checkTick(t, spell.String(), spell.ExpectedTickDamage(sim, target), r.base)
		w.AddStatDynamic(sim, stats.SpellPower, 100)
		dot.Apply(sim)
		checkTick(t, "+100 SP", spell.ExpectedTickDamage(sim, target), r.base+20)
		dot.TickOnce(sim)
		checkTick(t, "snapshot tick", spell.SpellMetrics[0].TotalDamage, r.base+20)
	}
}

func TestForeverCorruptionReapplication(t *testing.T) {
	sim, w := corruptionSim(14, "005")
	spell, target := w.Corruption[1], w.CurrentTarget
	dot := spell.Dot(target)
	cast := func() {
		t.Helper()
		if !spell.Cast(sim, target) || !dot.IsActive() || dot.TickCount != 0 {
			t.Fatalf("6222 did not restart at %v", sim.CurrentTime)
		}
	}
	cast()
	// Reapply between ticks. The old schedule must stop and the talent must not stack.
	sim.AddPendingAction(&core.PendingAction{NextActionAt: 4 * time.Second, OnAction: func(sim *core.Simulation) {
		cast()
		w.AddStatDynamic(sim, stats.SpellPower, 100)
		checkTick(t, "active snapshot", spell.ExpectedTickDamageFromCurrentSnapshot(sim, target), 14.3)
		checkTick(t, "new cast prediction", spell.ExpectedTickDamage(sim, target), 36.3)
	}})
	sim.AddPendingAction(&core.PendingAction{NextActionAt: 20 * time.Second, OnAction: func(sim *core.Simulation) {
		if dot.IsActive() {
			t.Fatal("refreshed Corruption did not expire")
		}
		cast()
		checkTick(t, "fresh snapshot", spell.ExpectedTickDamageFromCurrentSnapshot(sim, target), 36.3)
	}})
	var damage float64
	var times []time.Duration
	for !sim.Step() {
		total := spell.SpellMetrics[0].TotalDamage
		if total != damage {
			times = append(times, sim.CurrentTime)
			want := 14.3
			if sim.CurrentTime >= 20*time.Second {
				want = 36.3
			}
			checkTick(t, "reapplied tick", total-damage, want)
			damage = total
		}
	}
	if !slices.Equal(times, []time.Duration{3 * time.Second, 7 * time.Second, 10 * time.Second, 13 * time.Second, 16 * time.Second, 19 * time.Second, 23 * time.Second}) {
		t.Fatalf("unexpected ticks at %v", times)
	}
}

// All three allocations spend exactly the five points available at level 14.
func TestForeverCorruptionSupport(t *testing.T) {
	if r := core.RunRaidSim(corruptionRequest(14, "005")); r.Error != nil || r.IterationsDone != 1 || len(r.UnmodelledTalents) != 0 {
		t.Fatalf("005 rejected: %v %v", r.Error, r.UnmodelledTalents)
	}
	for build, name := range map[string]string{"014": "Suppression", "104": "Improved Life Tap"} {
		req := corruptionRequest(14, build)
		if r := core.RunRaidSim(req); !strings.Contains(r.GetError().GetMessage(), name) || r.RaidMetrics != nil || r.IterationsDone != 0 {
			t.Fatalf("sim %s: expected refusal for %s, got %v", build, name, r.Error)
		}
		bulk := core.RunBulkSim(&proto.BulkSimRequest{BaseSettings: req, BulkSettings: &proto.BulkSettings{}})
		if !strings.Contains(bulk.GetError().GetMessage(), name) || bulk.EquippedGearResult != nil || len(bulk.Results) != 0 {
			t.Fatalf("bulk %s: expected refusal for %s, got %v", build, name, bulk.Error)
		}
	}
}

func TestForeverCorruptionRefresh(t *testing.T) {
	for _, build := range []string{"000", "005"} {
		sim, w := corruptionSim(14, build)
		spell := w.Corruption[1]
		spell.CurDot().Apply(sim)
		refresh := w.NewAPLValue(w.Rotation, &proto.APLValue{
			Value: &proto.APLValue_WarlockShouldRefreshCorruption{
				WarlockShouldRefreshCorruption: &proto.APLValueWarlockShouldRefreshCorruption{},
			},
		})
		if refresh.GetBool(sim) {
			t.Errorf("%s refreshed unchanged Corruption", build)
		}
		w.PseudoStats.DamageDealtMultiplier *= 1.2
		if !refresh.GetBool(sim) {
			t.Errorf("%s missed 20%% refresh", build)
		}
	}
}

// The retained SoD copy spells use the source base snapshot and their own modifiers.
func TestForeverCorruptionCopies(t *testing.T) {
	for _, build := range []string{"000", "005"} {
		req := corruptionRequest(60, build)
		req.Raid.Parties[0].Players[0].Equipment.Items = []*proto.ItemSpec{
			{Id: 236066, Rune: int32(proto.WarlockRune_RuneBeltInvocation)}, {Id: 236059}, {Id: 236060}, {Id: 236061},
		}
		sim := core.NewSim(req, simsignals.CreateSignals())
		sim.Reset()
		w := sim.Raid.Parties[0].Players[0].(*DpsWarlock)
		spell := w.Corruption[6]
		dot := spell.CurDot()
		invocation := w.GetSpell(core.ActionID{SpellID: 426241})
		pulse := w.GetSpell(core.ActionID{SpellID: 1219428})
		dot.Apply(sim)
		want := spell.ExpectedTickDamageFromCurrentSnapshot(sim, w.CurrentTarget)
		checkTick(t, "Invocation on gain", invocation.SpellMetrics[0].TotalDamage, want)
		w.OnSpellHitDealt(sim, w.ShadowBolt[0], &core.SpellResult{Target: w.CurrentTarget, Outcome: core.OutcomeCrit})
		checkTick(t, "Plagueheart", pulse.SpellMetrics[0].TotalDamage, 0.33*want)
		for dot.TickCount < 4 {
			if sim.Step() {
				t.Fatal("Corruption expired before the late refresh")
			}
		}
		checkTick(t, "scheduled", spell.SpellMetrics[0].TotalDamage, 4*want)
		before := invocation.SpellMetrics[0].TotalDamage
		dot.ApplyOrReset(sim)
		checkTick(t, "Invocation on refresh", invocation.SpellMetrics[0].TotalDamage-before, 2*want)
		t.Logf("%s tick=%.3f Invocation=%.3f late=%.3f pulse=%.3f", build, want, before, invocation.SpellMetrics[0].TotalDamage-before, pulse.SpellMetrics[0].TotalDamage)
	}
}
