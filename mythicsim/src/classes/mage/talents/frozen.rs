use crate::{
    contracts::prepared_v2::{ActionId, Aura, PreparedV2},
    core::fight::{AuraBehavior, AuraRef, Fight, Side, SpellId, SpellResult},
    prepare::spelldata::{must_find, Ladder},
};

use super::super::agent::MageAgent;

const FROST_NOVA: i32 = 122;
const FROSTBITE: i32 = 12494;
const FROSTBITE_CHANCE: [f64; 4] = [0.0, 0.05, 0.10, 0.15];
const FREEZES: [(&str, i32); 2] = [("Frost Nova", FROST_NOVA), ("Frostbite", FROSTBITE)];

pub(crate) fn prepare(prepared: &mut PreparedV2) {
    for (label, spell_id) in FREEZES {
        let id = ActionId {
            spell_id,
            ..ActionId::default()
        };
        if !prepared
            .target
            .auras
            .iter()
            .any(|aura| aura.action_id.as_ref() == Some(&id))
        {
            prepared.target.auras.push(debuff(label, id));
        }
    }
}

fn debuff(label: &str, id: ActionId) -> Aura {
    Aura {
        label: label.to_owned(),
        tag: None,
        duration_ns: must_find(id.spell_id).duration(),
        action_id: Some(id),
        action_id_for_proc: None,
        max_stacks: 0,
        active: false,
        stacks: 0,
        callbacks: Vec::new(),
        icd: None,
        exclusive_effects: 0,
        displaced_by: None,
        blocked_at_reset: false,
        metrics_hidden: false,
        exclusive_memberships: Vec::new(),
    }
}

pub(crate) struct Frozen {
    auras: Vec<[AuraRef; 2]>,
    frostbite_chance: f64,
    pub(crate) shatter_crit: f64,
}

impl Frozen {
    pub(crate) fn bind(fight: &mut Fight<MageAgent>, prepared: &PreparedV2) -> Self {
        let rank = |talent| prepared.player.talents.get(talent).copied().unwrap_or(0);
        let frostbite_chance = FROSTBITE_CHANCE
            .get(rank("frostbite") as usize)
            .copied()
            .unwrap_or(0.0);
        let auras = (0..fight.targets.len())
            .map(|position| {
                let side = Side::target(position);
                // Extra targets copy the first target's aura slots on the first run.
                let tracker_side = if fight.trackers[side.index()].auras.is_empty() {
                    Side::Target
                } else {
                    side
                };
                let tracker = &mut fight.trackers[tracker_side.index()];
                FREEZES.map(|(label, spell_id)| {
                    let id = ActionId {
                        spell_id,
                        ..ActionId::default()
                    };
                    let index = tracker.find_by_id(&id).unwrap_or_else(|| {
                        let index = tracker.auras.len();
                        tracker.register(&debuff(label, id), AuraBehavior::Inert, None);
                        index
                    });
                    AuraRef { side, index }
                })
            })
            .collect();
        Self {
            auras,
            frostbite_chance,
            shatter_crit: Ladder::talent(11170, 3).value_at(rank("shatter")),
        }
    }

    pub(crate) fn active(&self, fight: &Fight<MageAgent>, target: Side) -> bool {
        target.target_position().is_some_and(|position| {
            self.auras[position]
                .iter()
                .any(|&aura| fight.aura(aura).active)
        })
    }

    pub(crate) fn landed(
        &self,
        fight: &Fight<MageAgent>,
        spell: SpellId,
        result: &SpellResult,
    ) -> Option<(AuraRef, f64)> {
        let position = result.target.target_position()?;
        let state = &fight.spells[spell];
        if !result.landed() || state.caster != Side::Player {
            return None;
        }
        match state.class_spell.as_deref() {
            Some("frost_nova") => Some((self.auras[position][0], 1.0)),
            Some("frostbolt" | "frostfire_bolt" | "cone_of_cold" | "improved_blizzard") => {
                Some((self.auras[position][1], self.frostbite_chance))
            }
            _ => None,
        }
    }
}
