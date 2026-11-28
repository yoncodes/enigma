use crate::engine::{manager::BattleManagers, skill::action::SkillRequest};

use super::registry::BuffActKind;

pub(super) fn supports(args: &[i32]) -> bool {
    args == [1]
}

pub(crate) fn rank(managers: &BattleManagers, skill: SkillRequest) -> i32 {
    let rank = managers.catalog().skill_rank(skill.skill_id);
    if (1..=2).contains(&rank)
        && managers
            .buff
            .has_buff_act_kind(skill.source_uid, BuffActKind::SkillLevelJudgeAdd)
    {
        return rank + 1;
    }
    rank
}
