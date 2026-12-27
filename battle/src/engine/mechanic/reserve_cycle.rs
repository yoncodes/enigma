use crate::engine::{
    fight::{reserve::PromotionBatch, rules::Side},
    manager::BattleManagers,
    skill::buff_act::registry::BuffActKind,
};

#[derive(Clone, Copy)]
pub(crate) enum Window<'a> {
    ActionDrain,
    AfterAction,
    AfterReaction(&'a [i64]),
    EndOfPhase,
}

pub(crate) fn has_pending_promotion(managers: &BattleManagers, uid: i64, team_type: i32) -> bool {
    managers
        .entity
        .has_pending_reserve_promotion(uid, &managers.hp)
        || (managers
            .buff
            .has_buff_act_kind(uid, BuffActKind::CycleToSub)
            && managers
                .entity
                .team_has_pending_promotion(team_type, &managers.hp))
}

pub(crate) fn promote(managers: &mut BattleManagers, window: Window<'_>) -> PromotionBatch {
    let mut promotions = Vec::new();
    loop {
        let battle_rule = &managers.battle_rule;
        let buffs = &managers.buff;
        let batch =
            managers
                .entity
                .promote_reserves_matching(&managers.hp, |uid, team| match window {
                    Window::ActionDrain => Side::Attacker.is(team),
                    Window::AfterAction | Window::AfterReaction(_) => {
                        !Side::Attacker.is(team)
                            && (battle_rule.promotes_reserves_immediately(team)
                                || buffs.has_buff_act_kind(uid, BuffActKind::CycleToSub))
                            && match window {
                                Window::AfterReaction(defeated) => defeated.contains(&uid),
                                _ => true,
                            }
                    }
                    Window::EndOfPhase => true,
                });
        if batch.is_empty() {
            break;
        }
        for mut promotion in batch {
            let route = managers
                .buff
                .active_act_definitions(promotion.defeated_uid)
                .find_map(|definition| definition.state.hooks.reserve_promotion);
            if let Some(route) = route {
                promotion.queued_reserve =
                    Some(managers.queue_reserve_cycle((route.plan)(&promotion)));
            }
            managers.buff.sync_promotion(&promotion);
            if let Some(entering) = managers.entity_snapshot(promotion.entering_uid) {
                promotion.entering = entering;
            }
            promotions.push(promotion);
        }
    }
    PromotionBatch::new(promotions)
}
