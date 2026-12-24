package rogue

import (
	"time"

	"github.com/wowsims/sod/sim/core"
)

func (rogue *Rogue) registerSinisterStrikeSpell() {
	levels := [...]int32{1, 6, 14, 22, 30, 38, 46, 54}
	rank := 0
	for rank+1 < len(levels) && levels[rank+1] <= rogue.Level {
		rank++
	}
	spellID := [...]int32{1752, 1757, 1758, 1759, 1760, 8621, 11293, 11294}[rank]
	flatDamageBonus := [...]float64{3, 6, 10, 15, 22, 33, 52, 68}[rank]

	rogue.SinisterStrike = rogue.RegisterSpell(core.SpellConfig{
		ClassSpellMask: ClassSpellMask_RogueSinisterStrike,
		ActionID:       core.ActionID{SpellID: spellID},
		RequiredLevel:  int(levels[rank]),
		Rank:           rank + 1,
		SpellSchool:    core.SpellSchoolPhysical,
		DefenseType:    core.DefenseTypeMelee,
		ProcMask:       core.ProcMaskMeleeMHSpecial,
		Flags:          rogue.builderFlags(),
		MaxRange:       5,

		EnergyCost: core.EnergyCostOptions{
			Cost:   45,
			Refund: 0.8,
		},
		Cast: core.CastConfig{
			DefaultCast: core.Cast{
				GCD: time.Second,
			},
			IgnoreHaste: true,
		},

		CritDamageBonus: rogue.lethality(),

		DamageMultiplier: 1,
		ThreatMultiplier: 1,
		BonusCoefficient: 1,

		ApplyEffects: func(sim *core.Simulation, target *core.Unit, spell *core.Spell) {
			rogue.BreakStealth(sim)

			baseDamage := flatDamageBonus + spell.Unit.MHNormalizedWeaponDamage(sim, spell.MeleeAttackPower())
			result := spell.CalcAndDealDamage(sim, target, baseDamage, spell.OutcomeMeleeWeaponSpecialHitAndCrit)

			if result.Landed() {
				rogue.AddComboPoints(sim, 1, target, spell.ComboPointMetrics())
			} else {
				spell.IssueRefund(sim)
			}
		},
	})
}
