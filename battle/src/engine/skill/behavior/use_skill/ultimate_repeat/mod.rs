use crate::engine::{
    event::payload::BattleEvent,
    runtime::determinism::RoundDeterminism,
    skill::{
        action::{SkillRequest, SkillTrigger},
        behavior::classify::BehaviorKind,
        condition::{
            ParsedConditionKind,
            registry::{AFTER_HIT_RANDOM_KEY, AFTER_ULTIMATE_KEY},
        },
        effect::SkillEffectSlot,
        rule::output::RuleOp,
        target::request::MAIN_ALLIES_TARGET_CODE,
    },
};

pub(crate) struct UltimateRepeat {
    random_opcode: i32,
    threshold: i32,
}

impl UltimateRepeat {
    pub(crate) fn from_slot(slot: &SkillEffectSlot) -> Option<Self> {
        if slot.behavior.spec.kind != BehaviorKind::DirectUseGroupAndStarSkill
            || slot.behavior.args != [3, 4]
            || !slot.target_from_condition
            || slot.condition_target.code != MAIN_ALLIES_TARGET_CODE
            || slot.target.code != MAIN_ALLIES_TARGET_CODE
        {
            return None;
        }
        let [ultimate, random] = slot.conditions.as_slice() else {
            return None;
        };
        if !AFTER_ULTIMATE_KEY.matches(ultimate.opcode, &ultimate.type_name)
            || !AFTER_HIT_RANDOM_KEY.matches(random.opcode, &random.type_name)
        {
            return None;
        }
        let ParsedConditionKind::Random { threshold } = random.kind else {
            return None;
        };
        Some(Self {
            random_opcode: random.opcode,
            threshold,
        })
    }

    pub(crate) fn random_opcode(&self) -> i32 {
        self.random_opcode
    }

    pub(crate) fn accepts(&self, event: Option<&BattleEvent>) -> bool {
        event
            .and_then(BattleEvent::skill_action_event)
            .is_some_and(|action| action.trigger != SkillTrigger::UltimateRepeat)
    }

    pub(crate) fn select_targets(
        &self,
        rule: SkillRequest,
        event: &BattleEvent,
        candidates: Vec<i64>,
        determinism: &mut RoundDeterminism,
    ) -> Vec<i64> {
        if let Some(action) = event.skill_action_event()
            && let Some(targets) =
                determinism.take_ultimate_repeat_targets(rule, action.skill_id, &candidates)
        {
            return targets;
        }
        candidates
            .into_iter()
            .filter(|_| determinism.roll_permille(self.threshold))
            .collect()
    }

    pub(super) fn mark_casts(&self, ops: &mut [RuleOp]) {
        for op in ops {
            if let RuleOp::Skill(cast) = op {
                cast.trigger = SkillTrigger::UltimateRepeat;
            }
        }
    }
}
