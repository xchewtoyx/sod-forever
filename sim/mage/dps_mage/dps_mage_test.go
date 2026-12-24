package dps_mage

import (
	"testing"

	_ "github.com/wowsims/sod/sim/common"
	"github.com/wowsims/sod/sim/core"
	"github.com/wowsims/sod/sim/core/proto"
)

func init() {
	RegisterDPSMage()
}

func TestArcane(t *testing.T) {
	core.RunTestSuite(t, t.Name(), core.FullCharacterTestSuiteGenerator([]core.CharacterSuiteConfig{
		{
			Class:      proto.Class_ClassMage,
			Level:      25,
			Race:       proto.Race_RaceTroll,
			OtherRaces: []proto.Race{proto.Race_RaceGnome},

			Talents:          Phase1TalentsArcane,
			GearSet:          core.GetGearSet("../../../ui/mage/gear_sets", "p1_generic"),
			Rotation:         core.GetAplRotation("../../../ui/mage/apls", "p1_arcane"),
			Buffs:            core.FullBuffsPhase1,
			Consumes:         Phase1Consumes,
			SpecOptions:      core.SpecOptionsCombo{Label: "Arcane", SpecOptions: PlayerOptionsArcane},
			StartingDistance: core.MaxShortSpellRange,

			ItemFilter:      ItemFilters,
			EPReferenceStat: proto.Stat_StatSpellPower,
			StatsToWeigh:    Stats,
		},
		{
			Class:      proto.Class_ClassMage,
			Level:      40,
			Race:       proto.Race_RaceTroll,
			OtherRaces: []proto.Race{proto.Race_RaceGnome},

			Talents:          Phase2TalentsArcane,
			GearSet:          core.GetGearSet("../../../ui/mage/gear_sets", "p2_arcane"),
			Rotation:         core.GetAplRotation("../../../ui/mage/apls", "p2_arcane"),
			Buffs:            core.FullBuffsPhase2,
			Consumes:         Phase2Consumes,
			SpecOptions:      core.SpecOptionsCombo{Label: "Arcane", SpecOptions: PlayerOptionsArcane},
			StartingDistance: core.MaxShortSpellRange,

			ItemFilter:      ItemFilters,
			EPReferenceStat: proto.Stat_StatSpellPower,
			StatsToWeigh:    Stats,
		},
		{
			Class:      proto.Class_ClassMage,
			Phase:      4,
			Level:      60,
			Race:       proto.Race_RaceTroll,
			OtherRaces: []proto.Race{proto.Race_RaceGnome},

			Talents:          Phase4TalentsArcane,
			GearSet:          core.GetGearSet("../../../ui/mage/gear_sets", "p4_arcane"),
			Rotation:         core.GetAplRotation("../../../ui/mage/apls", "p4_arcane"),
			Buffs:            core.FullBuffsPhase4,
			Consumes:         Phase4Consumes,
			SpecOptions:      core.SpecOptionsCombo{Label: "Arcane", SpecOptions: PlayerOptionsArcane},
			StartingDistance: core.MaxShortSpellRange,

			ItemFilter:      ItemFilters,
			EPReferenceStat: proto.Stat_StatSpellPower,
			StatsToWeigh:    Stats,
		},
		{
			Class:      proto.Class_ClassMage,
			Phase:      5,
			Level:      60,
			Race:       proto.Race_RaceTroll,
			OtherRaces: []proto.Race{proto.Race_RaceGnome},

			Talents:          Phase5TalentsArcane,
			GearSet:          core.GetGearSet("../../../ui/mage/gear_sets", "p5_arcane"),
			Rotation:         core.GetAplRotation("../../../ui/mage/apls", "p5_spellfrost"),
			Buffs:            core.FullBuffsPhase5,
			Consumes:         Phase5Consumes,
			SpecOptions:      core.SpecOptionsCombo{Label: "Arcane", SpecOptions: PlayerOptionsArcane},
			StartingDistance: core.MaxShortSpellRange,

			ItemFilter:      ItemFilters,
			EPReferenceStat: proto.Stat_StatSpellPower,
			StatsToWeigh:    Stats,
		},
	}))
}

func TestFire(t *testing.T) {
	core.RunTestSuite(t, t.Name(), core.FullCharacterTestSuiteGenerator([]core.CharacterSuiteConfig{
		{
			Class:      proto.Class_ClassMage,
			Level:      25,
			Race:       proto.Race_RaceTroll,
			OtherRaces: []proto.Race{proto.Race_RaceGnome},

			Talents:          Phase1TalentsFire,
			GearSet:          core.GetGearSet("../../../ui/mage/gear_sets", "p1_fire"),
			Rotation:         core.GetAplRotation("../../../ui/mage/apls", "p1_fire"),
			Buffs:            core.FullBuffsPhase1,
			Consumes:         Phase1Consumes,
			SpecOptions:      core.SpecOptionsCombo{Label: "Fire", SpecOptions: PlayerOptionsFire},
			StartingDistance: core.MaxShortSpellRange,

			ItemFilter:      ItemFilters,
			EPReferenceStat: proto.Stat_StatSpellPower,
			StatsToWeigh:    Stats,
		},
		{
			Class:      proto.Class_ClassMage,
			Level:      40,
			Race:       proto.Race_RaceTroll,
			OtherRaces: []proto.Race{proto.Race_RaceGnome},

			Talents:          Phase2TalentsFire,
			GearSet:          core.GetGearSet("../../../ui/mage/gear_sets", "p2_fire"),
			Rotation:         core.GetAplRotation("../../../ui/mage/apls", "p2_fire"),
			Buffs:            core.FullBuffsPhase2,
			Consumes:         Phase2Consumes,
			SpecOptions:      core.SpecOptionsCombo{Label: "Fire", SpecOptions: PlayerOptionsFire},
			StartingDistance: core.MaxShortSpellRange,

			ItemFilter:      ItemFilters,
			EPReferenceStat: proto.Stat_StatSpellPower,
			StatsToWeigh:    Stats,
		},
		{
			Class:      proto.Class_ClassMage,
			Level:      50,
			Race:       proto.Race_RaceTroll,
			OtherRaces: []proto.Race{proto.Race_RaceGnome},

			Talents:          Phase3TalentsFire,
			GearSet:          core.GetGearSet("../../../ui/mage/gear_sets", "p3_fire"),
			Rotation:         core.GetAplRotation("../../../ui/mage/apls", "p3_fire"),
			Buffs:            core.FullBuffsPhase3,
			Consumes:         Phase3Consumes,
			SpecOptions:      core.SpecOptionsCombo{Label: "Fire", SpecOptions: PlayerOptionsFire},
			StartingDistance: core.MaxShortSpellRange,

			ItemFilter:      ItemFilters,
			EPReferenceStat: proto.Stat_StatSpellPower,
			StatsToWeigh:    Stats,
		},
		{
			Class:      proto.Class_ClassMage,
			Phase:      4,
			Level:      60,
			Race:       proto.Race_RaceTroll,
			OtherRaces: []proto.Race{proto.Race_RaceGnome},

			Talents:          Phase5TalentsFire,
			GearSet:          core.GetGearSet("../../../ui/mage/gear_sets", "p4_fire"),
			Rotation:         core.GetAplRotation("../../../ui/mage/apls", "p4_fire"),
			Buffs:            core.FullBuffsPhase4,
			Consumes:         Phase4Consumes,
			SpecOptions:      core.SpecOptionsCombo{Label: "Fire", SpecOptions: PlayerOptionsFire},
			StartingDistance: core.MaxShortSpellRange,

			ItemFilter:      ItemFilters,
			EPReferenceStat: proto.Stat_StatSpellPower,
			StatsToWeigh:    Stats,
		},
		{
			Class:      proto.Class_ClassMage,
			Phase:      5,
			Level:      60,
			Race:       proto.Race_RaceTroll,
			OtherRaces: []proto.Race{proto.Race_RaceGnome},

			Talents:          Phase5TalentsFire,
			GearSet:          core.GetGearSet("../../../ui/mage/gear_sets", "p5_fire"),
			Rotation:         core.GetAplRotation("../../../ui/mage/apls", "p5_fire"),
			Buffs:            core.FullBuffsPhase5,
			Consumes:         Phase5Consumes,
			SpecOptions:      core.SpecOptionsCombo{Label: "Fire", SpecOptions: PlayerOptionsFire},
			StartingDistance: core.MaxShortSpellRange,

			ItemFilter:      ItemFilters,
			EPReferenceStat: proto.Stat_StatSpellPower,
			StatsToWeigh:    Stats,
		},
		core.GetTestBuildFromJSON(proto.Class_ClassMage, 6, 60, "../../../ui/mage/builds", "p6_fire", ItemFilters, proto.Stat_StatSpellPower, Stats),
		core.GetTestBuildFromJSON(proto.Class_ClassMage, 7, 60, "../../../ui/mage/builds", "p7_fire", ItemFilters, proto.Stat_StatSpellPower, Stats),
	}))
}

func TestFrost(t *testing.T) {
	core.RunTestSuite(t, t.Name(), core.FullCharacterTestSuiteGenerator([]core.CharacterSuiteConfig{
		{
			Class:      proto.Class_ClassMage,
			Level:      50,
			Race:       proto.Race_RaceTroll,
			OtherRaces: []proto.Race{proto.Race_RaceGnome},

			Talents:          Phase3TalentsFrost,
			GearSet:          core.GetGearSet("../../../ui/mage/gear_sets", "p3_frost_ffb"),
			Rotation:         core.GetAplRotation("../../../ui/mage/apls", "p3_frost"),
			Buffs:            core.FullBuffsPhase3,
			Consumes:         Phase3Consumes,
			SpecOptions:      core.SpecOptionsCombo{Label: "Frost", SpecOptions: PlayerOptionsFrost},
			StartingDistance: core.MaxShortSpellRange,

			ItemFilter:      ItemFilters,
			EPReferenceStat: proto.Stat_StatSpellPower,
			StatsToWeigh:    Stats,
		},
		{
			Class:      proto.Class_ClassMage,
			Phase:      4,
			Level:      60,
			Race:       proto.Race_RaceTroll,
			OtherRaces: []proto.Race{proto.Race_RaceGnome},

			Talents:          Phase4TalentsFrost,
			GearSet:          core.GetGearSet("../../../ui/mage/gear_sets", "p4_frost"),
			Rotation:         core.GetAplRotation("../../../ui/mage/apls", "p4_frost"),
			Buffs:            core.FullBuffsPhase4,
			Consumes:         Phase4Consumes,
			SpecOptions:      core.SpecOptionsCombo{Label: "Frost", SpecOptions: PlayerOptionsFrost},
			StartingDistance: core.MaxShortSpellRange,

			ItemFilter:      ItemFilters,
			EPReferenceStat: proto.Stat_StatSpellPower,
			StatsToWeigh:    Stats,
		},
		{
			Class:      proto.Class_ClassMage,
			Phase:      5,
			Level:      60,
			Race:       proto.Race_RaceTroll,
			OtherRaces: []proto.Race{proto.Race_RaceGnome},

			Talents:          phase5talentsfrost,
			GearSet:          core.GetGearSet("../../../ui/mage/gear_sets", "p5_frost"),
			Rotation:         core.GetAplRotation("../../../ui/mage/apls", "p5_spellfrost"),
			Buffs:            core.FullBuffsPhase5,
			Consumes:         Phase5Consumes,
			SpecOptions:      core.SpecOptionsCombo{Label: "Frost", SpecOptions: PlayerOptionsFrost},
			StartingDistance: core.MaxShortSpellRange,

			ItemFilter:      ItemFilters,
			EPReferenceStat: proto.Stat_StatSpellPower,
			StatsToWeigh:    Stats,
		},
		core.GetTestBuildFromJSON(proto.Class_ClassMage, 6, 60, "../../../ui/mage/builds", "p6_frost", ItemFilters, proto.Stat_StatSpellPower, Stats),
		core.GetTestBuildFromJSON(proto.Class_ClassMage, 7, 60, "../../../ui/mage/builds", "p7_frost", ItemFilters, proto.Stat_StatSpellPower, Stats),
	}))
}

var Phase1TalentsArcane = "050205002"
var Phase1TalentsFire = "-2550020101"

var Phase2TalentsArcane = "051205003000301531"
var Phase2TalentsFire = "-25500201030033131"
var Phase2TalentsFrostfire = Phase2TalentsFire

var Phase3TalentsFire = "-20503201030033131-2035"
var Phase3TalentsFrost = "-00503-203502030001301051"

var Phase4TalentsArcane = "051005002000301531-00403-203500000000001"
var Phase4TalentsFire = "0002-05520201230033131-203500000000001"
var Phase4TalentsFrost = "-20503000230021-20350203000130105"

var Phase5TalentsArcane = "001225000000301531--203502000000301"
var Phase5TalentsFire = "0002-05520201230033131-203500000000001"
var phase5talentsfrost = "051005--203532031021331051"

var PlayerOptionsArcane = &proto.Player_Mage{
	Mage: &proto.Mage{
		Options: &proto.Mage_Options{
			Armor: proto.Mage_Options_MageArmor,
		},
	},
}

var PlayerOptionsFire = &proto.Player_Mage{
	Mage: &proto.Mage{
		Options: &proto.Mage_Options{
			Armor: proto.Mage_Options_MoltenArmor,
		},
	},
}

var PlayerOptionsFrost = &proto.Player_Mage{
	Mage: &proto.Mage{
		Options: &proto.Mage_Options{
			Armor: proto.Mage_Options_IceArmor,
		},
	},
}

var Phase1Consumes = core.ConsumesCombo{
	Label: "P1-Consumes",
	Consumes: &proto.Consumes{
		DefaultPotion: proto.Potions_ManaPotion,
		FirePowerBuff: proto.FirePowerBuff_ElixirOfFirepower,
		Food:          proto.Food_FoodSmokedSagefish,
		MainHandImbue: proto.WeaponImbue_BlackfathomManaOil,
	},
}

var Phase2Consumes = core.ConsumesCombo{
	Label: "P2-Consumes",
	Consumes: &proto.Consumes{
		DefaultPotion:  proto.Potions_GreaterManaPotion,
		FirePowerBuff:  proto.FirePowerBuff_ElixirOfFirepower,
		FrostPowerBuff: proto.FrostPowerBuff_ElixirOfFrostPower,
		Food:           proto.Food_FoodSagefishDelight,
		MainHandImbue:  proto.WeaponImbue_LesserWizardOil,
		SpellPowerBuff: proto.SpellPowerBuff_LesserArcaneElixir,
	},
}

var Phase3Consumes = core.ConsumesCombo{
	Label: "P3-Consumes",
	Consumes: &proto.Consumes{
		DefaultPotion:  proto.Potions_MajorManaPotion,
		FirePowerBuff:  proto.FirePowerBuff_ElixirOfGreaterFirepower,
		FrostPowerBuff: proto.FrostPowerBuff_ElixirOfFrostPower,
		Food:           proto.Food_FoodNightfinSoup,
		MainHandImbue:  proto.WeaponImbue_WizardOil,
		SpellPowerBuff: proto.SpellPowerBuff_ArcaneElixir,
	},
}

var Phase4Consumes = core.ConsumesCombo{
	Label: "P4-Consumes",
	Consumes: &proto.Consumes{
		DefaultPotion:  proto.Potions_MajorManaPotion,
		Flask:          proto.Flask_FlaskOfSupremePower,
		FirePowerBuff:  proto.FirePowerBuff_ElixirOfGreaterFirepower,
		FrostPowerBuff: proto.FrostPowerBuff_ElixirOfFrostPower,
		Food:           proto.Food_FoodRunnTumTuberSurprise,
		MainHandImbue:  proto.WeaponImbue_WizardOil,
		SpellPowerBuff: proto.SpellPowerBuff_GreaterArcaneElixir,
	},
}

var Phase5Consumes = core.ConsumesCombo{
	Label: "P5-Consumes",
	Consumes: &proto.Consumes{
		DefaultPotion:  proto.Potions_MajorManaPotion,
		Flask:          proto.Flask_FlaskOfSupremePower,
		FirePowerBuff:  proto.FirePowerBuff_ElixirOfGreaterFirepower,
		FrostPowerBuff: proto.FrostPowerBuff_ElixirOfFrostPower,
		Food:           proto.Food_FoodRunnTumTuberSurprise,
		MainHandImbue:  proto.WeaponImbue_BrilliantWizardOil,
		SpellPowerBuff: proto.SpellPowerBuff_GreaterArcaneElixir,
	},
}

var ItemFilters = core.ItemFilter{
	WeaponTypes: []proto.WeaponType{
		proto.WeaponType_WeaponTypeDagger,
		proto.WeaponType_WeaponTypeSword,
		proto.WeaponType_WeaponTypeOffHand,
		proto.WeaponType_WeaponTypeStaff,
	},
	ArmorType: proto.ArmorType_ArmorTypeCloth,
	RangedWeaponTypes: []proto.RangedWeaponType{
		proto.RangedWeaponType_RangedWeaponTypeWand,
	},
}

var Stats = []proto.Stat{
	proto.Stat_StatIntellect,
	proto.Stat_StatSpellPower,
	proto.Stat_StatArcanePower,
	proto.Stat_StatFirePower,
	proto.Stat_StatFrostPower,
	proto.Stat_StatSpellHit,
	proto.Stat_StatSpellCrit,
}
