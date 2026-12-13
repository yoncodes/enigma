use crate::engine::skill::{
    condition::registry::{
        self as condition_registry, ConditionRole, ROUND_START_ELECTRIC_FIELD_ABSENCE_KEY,
    },
    effect::slot::SkillEffectSlot,
    subscriber::SetupSubscriber,
};

use super::*;

#[derive(Default)]
pub(crate) struct OpeningFields {
    assigned: Vec<SetupSubscriber>,
}

impl OpeningFields {
    pub(crate) fn deploy(
        &mut self,
        managers: &mut BattleManagers,
        pool: &TargetPool,
        catalog: &SkillEffectCatalog,
        determinism: &mut RoundDeterminism,
        context: TargetContext,
        owner_uids: &[i64],
    ) -> Result<DrainResult, DrainError> {
        let assigned = RefCell::new(&mut self.assigned);
        let battle_catalog = managers.catalog();
        let key = ROUND_START_ELECTRIC_FIELD_ABSENCE_KEY;
        let definition = condition_registry::find_key(key.opcode, key.type_name)
            .expect("opening field absence rule is registered");
        let ConditionRole::Setup { stage, priority } = definition.role else {
            unreachable!("opening field absence rule must remain a setup route");
        };
        let select = |subscriber: &SetupSubscriber, slot: &SkillEffectSlot| {
            if !slot.admits_opening_electric_field(subscriber.key, battle_catalog) {
                return false;
            }
            assigned.borrow_mut().push(*subscriber);
            true
        };
        run_skill_then_buff_act_setup_stage_filtered(
            BattleAccess::new(managers, pool, catalog, determinism, context),
            crate::engine::runtime::drain::entry::setup::SetupSelection {
                stage,
                priority,
                owner_uids: Some(owner_uids),
                excluded_owner_uids: &[],
            },
            false,
            SetupSkillFilter::Select(&select),
            false,
            SetupFrameContainer::Standalone,
            DefenderCardCleanupOwner::DeathAction,
        )
    }

    pub(crate) fn includes_remaining(&self, subscriber: &SetupSubscriber) -> bool {
        !self.assigned.contains(subscriber)
    }
}
