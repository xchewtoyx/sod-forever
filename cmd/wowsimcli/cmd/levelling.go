package cmd

import (
	"fmt"

	"github.com/wowsims/sod/sim/core/proto"
	"github.com/wowsims/sod/sim/core/stats"
)

// ClassicDB creature_template_classlevelstats, class 1, levels 10–62.
var mobArmor = [...]float64{
	512, 538, 573, 608, 642, 677, 713, 748, 782, 817,
	852, 888, 922, 957, 992, 1026, 1061, 1097, 1130, 1165,
	1200, 1234, 1270, 1304, 1340, 1373, 1480, 1593, 1709, 1834,
	1964, 2101, 2246, 2397, 2557, 2725, 2780, 2835, 2888, 2944,
	2999, 3052, 3108, 3163, 3216, 3271, 3327, 3380, 3435, 3489,
	3791, 4091, 4391,
}

func applyLevelling(req *proto.RaidSimRequest, name string) error {
	if len(req.Raid.GetParties()) != 1 || len(req.Raid.Parties[0].GetPlayers()) != 1 {
		return fmt.Errorf("levelling requires exactly one player")
	}
	party := req.Raid.Parties[0]
	p := party.Players[0]
	level := p.GetLevel()
	if level < 10 || level > 60 {
		return fmt.Errorf("levelling requires level 10–60")
	}
	if name == "levelling+2" {
		level += 2
	} else if name != "levelling" {
		return fmt.Errorf("unknown preset %q", name)
	}
	// Only enable existing SoD implementations with a known Forever trainer source.
	loadouts := [][]*proto.ItemSpec{p.Equipment.GetItems()}
	if p.EnableItemSwap {
		loadouts = append(loadouts, p.ItemSwap.GetItems())
	}
	for _, items := range loadouts {
		for _, item := range items {
			runeID := item.GetRune()
			switch {
			case runeID == 0:
			case runeID == int32(proto.MageRune_RuneBeltFrostfireBolt) && p.Class == proto.Class_ClassMage && p.Level >= 40:
			case runeID == int32(proto.PriestRune_RuneHandsShadowWordDeath) && p.Class == proto.Class_ClassPriest && p.Level >= 32:
			default:
				return fmt.Errorf("rune %d is locked or unsupported for %s at level %d", runeID, p.Class, p.Level)
			}
		}
	}
	if p.Equipment == nil {
		p.Equipment = &proto.EquipmentSpec{}
	}
	req.Raid.Buffs, req.Raid.Debuffs, party.Buffs, p.Buffs, p.Consumes = nil, nil, nil, nil, nil
	req.Raid.TargetDummies = 0
	if p.Rotation != nil {
		p.Rotation.StrictSpellRanks = true
	}
	p.InFrontOfTarget = true
	target := &proto.Target{Level: level, Stats: stats.Stats{stats.Armor: mobArmor[level-10]}.ToFloatArray()}
	req.Encounter = &proto.Encounter{Duration: 30, Targets: []*proto.Target{target}}
	if req.SimOptions.GetIterations() <= 0 {
		return fmt.Errorf("set simOptions.iterations to a positive count")
	}
	return nil
}
