use crate::engine::{
    manager::{BattleManagers, buff::BuffManager},
    skill::action::SkillRequest,
};

use super::registry::BuffActKind;

pub(super) fn supports(args: &[i32]) -> bool {
    args == [1]
}

pub(crate) fn rank(managers: &BattleManagers, skill: SkillRequest) -> i32 {
    let rank = managers.catalog().skill_rank(skill.skill_id);
    incantation_rank(&managers.buff, skill.source_uid, rank)
}

pub(crate) fn incantation_rank(buffs: &BuffManager, owner_uid: i64, rank: i32) -> i32 {
    if (1..=2).contains(&rank)
        && buffs.has_buff_act_kind(owner_uid, BuffActKind::SkillLevelJudgeAdd)
    {
        return rank + 1;
    }
    rank
}
