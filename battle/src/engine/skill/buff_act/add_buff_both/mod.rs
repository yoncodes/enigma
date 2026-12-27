use crate::engine::{
    event::payload::BattleEvent,
    manager::{
        BattleManagers,
        buff::{
            BuffCommand, BuffConsume, BuffGrant, BuffRemove, BuffRemoveSelector, BuffSelector,
            DepletedBuff,
        },
    },
    skill::{
        action::SkillPhase,
        buff_act::{BuffActRuleOp, command_origin, registry::BuffActKind, subscriber_is_kind},
        rule::output::{BattleCommand, RuleOp},
        subscriber::BuffActSubscriber,
        target::TargetPool,
    },
};

pub fn scoped_rule_ops(
    managers: &BattleManagers,
    pool: &TargetPool,
    determinism: &mut crate::engine::runtime::determinism::RoundDeterminism,
    subscriber: &BuffActSubscriber,
    event: &BattleEvent,
) -> Option<Vec<BuffActRuleOp>> {
    if !subscriber_is_kind(subscriber, BuffActKind::AddBuffBoth) {
        return None;
    }
    let BattleEvent::SkillAction(action) = event else {
        return None;
    };
    if !action.is_attack || action.source_uid != subscriber.owner_uid {
        return Some(Vec::new());
    }
    let [enemy_buff_id, ally_target_code, ally_buff_id] = subscriber.args.as_slice() else {
        return None;
    };
    if *enemy_buff_id <= 0 || *ally_target_code <= 0 || *ally_buff_id <= 0 {
        return None;
    }
    let layers = managers
        .buff
        .instance_layers(subscriber.owner_uid, subscriber.buff_uid);
    if layers == 0 {
        return Some(Vec::new());
    }

    let origin = command_origin(subscriber)?;
    match action.phase {
        SkillPhase::AfterDamage => {
            let source_uid = if subscriber.source_uid == 0 {
                subscriber.owner_uid
            } else {
                subscriber.source_uid
            };
            let ally_targets = crate::engine::skill::target::TargetResolver::resolve(
                &crate::engine::skill::target::TargetRequest {
                    code: *ally_target_code,
                    raw: Vec::new(),
                },
                action.skill_id,
                subscriber.owner_uid,
                pool,
                determinism,
                Some(managers),
                Default::default(),
            );
            let field_enemies = pool.field_enemies(subscriber.owner_uid);
            let targets = action
                .attacked_target_uids
                .iter()
                .copied()
                .filter(|uid| field_enemies.iter().any(|enemy| enemy.uid == *uid))
                .map(|uid| (uid, *enemy_buff_id))
                .chain(ally_targets.into_iter().map(|uid| (uid, *ally_buff_id)))
                .collect::<Vec<_>>();
            Some(
                (0..layers)
                    .flat_map(|_| targets.iter().copied())
                    .map(|(target_uid, buff_id)| {
                        BuffActRuleOp::subscriber_from_owner(RuleOp::Command(BattleCommand::Buff(
                            BuffCommand::Grant(BuffGrant {
                                origin,
                                source_uid,
                                target_uid,
                                buff_id,
                                amount: None,
                                occurrences: 1,
                                child_uid_reservations: 0,
                            }),
                        )))
                    })
                    .collect(),
            )
        }
        SkillPhase::HitPassives => {
            let consume = if managers.catalog().buff_has_effect_count(subscriber.buff_id) {
                BuffCommand::ConsumeCount(BuffConsume {
                    origin,
                    target_uid: subscriber.owner_uid,
                    selector: BuffSelector::Uid(subscriber.buff_uid),
                    amount: 1,
                    depleted: DepletedBuff::Remove,
                })
            } else {
                BuffCommand::Remove(BuffRemove {
                    origin,
                    target_uid: subscriber.owner_uid,
                    selector: BuffRemoveSelector::Uid(subscriber.buff_uid),
                })
            };
            Some(vec![BuffActRuleOp::separate_subscriber_from_owner(
                RuleOp::Command(BattleCommand::Buff(consume)),
            )])
        }
        SkillPhase::SourceOpening
        | SkillPhase::Immediate
        | SkillPhase::Damage
        | SkillPhase::AdditionalDamage
        | SkillPhase::AfterHit => Some(Vec::new()),
    }
}

#[cfg(test)]
mod tests;
