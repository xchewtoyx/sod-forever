//! Adapters for the sod-forever levelling CLI.

use crate::classes;
use crate::contracts::{prepared_v2::PreparedV2, request::field_by_number};
use crate::prepare::attack::{AutoAttackOptions, Weapon};
use crate::prepare::env::AgentFactory;
use crate::prepare::{self, PrepareError, Rules};

pub struct TalentSlot {
    pub field: String,
    pub name: &'static str,
    pub max_ranks: Option<u32>,
}

/// Positional talent fields in the layout used by Forever preparation.
pub fn talent_layout(class: &str) -> Option<[Vec<TalentSlot>; 3]> {
    macro_rules! from_layout {
        ($layout:expr) => {
            $layout.map(|tree| {
                tree.iter()
                    .map(|talent| TalentSlot {
                        field: talent.field.into(),
                        name: talent.name,
                        max_ranks: Some(talent.max_ranks),
                    })
                    .collect()
            })
        };
    }
    use classes::*;
    Some(match class {
        "ClassWarrior" => from_layout!(warrior::prepare::talent_ranks::trees(Rules::Forever)),
        "ClassPaladin" => from_layout!(paladin::prepare::hotfix_113554::TREES),
        "ClassHunter" => from_layout!(hunter::prepare::FOREVER_TREES),
        "ClassRogue" => from_layout!(rogue::prepare::FOREVER_TREES),
        "ClassPriest" => proto_layout("proto.PriestTalents", priest::prepare::TALENT_TREE_SIZES),
        "ClassShaman" => from_layout!(shaman::prepare::layout::FOREVER_TREES),
        "ClassMage" => from_layout!(mage::prepare::FOREVER_TREES),
        "ClassWarlock" => proto_layout("proto.WarlockTalents", warlock::prepare::TALENT_TREE_SIZES),
        "ClassDruid" => from_layout!(druid::prepare::FOREVER_TREES),
        _ => return None,
    })
}

fn proto_layout(message: &str, sizes: [usize; 3]) -> [Vec<TalentSlot>; 3] {
    let mut number = 1;
    sizes.map(|size| {
        (0..size)
            .map(|_| {
                let (field, boolean) =
                    field_by_number(message, number).expect("talent field in pinned schema");
                number += 1;
                TalentSlot {
                    field,
                    name: "",
                    max_ranks: boolean.then_some(1),
                }
            })
            .collect()
    })
}

/// Prepare a levelling request with an optional explicit book and melee fallback.
pub fn prepare_request(
    request: &[u8],
    scenario: &str,
    auto_attack: bool,
    explicit_spellbook: bool,
) -> Result<PreparedV2, PrepareError> {
    let factory: AgentFactory = if auto_attack {
        |sim, unit, player| {
            let agent = classes::prepare_agent(sim, unit, player)?;
            let auto = &sim.unit(unit).auto_attacks;
            if !(auto.auto_swing_melee && auto.mh.swing_speed > 0.0
                || auto.auto_swing_ranged && auto.ranged.swing_speed > 0.0)
            {
                let weapon = sim.mh_weapon(unit).map_or_else(Weapon::unarmed, |item| {
                    Weapon::from_item(item, sim.unit(unit).pseudo_stats.bonus_mh_dps)
                });
                sim.enable_auto_attacks(
                    unit,
                    AutoAttackOptions {
                        main_hand: weapon,
                        auto_swing_melee: true,
                        ..Default::default()
                    },
                );
            }
            Ok(agent)
        }
    } else {
        classes::prepare_agent
    };
    let value = prepare::prepare_json_with_agent(
        request,
        scenario,
        Rules::Forever,
        Default::default(),
        factory,
        explicit_spellbook,
    )?;
    serde_json::from_value(value)
        .map_err(|err| PrepareError::Invalid(format!("prepared output: {err}")))
}
