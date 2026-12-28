use crate::engine::{
    entity::attr::AttrId,
    manager::{
        BattleManagers,
        buff::ActiveBuffFeature,
        hp::{HpCommand, MaxHpAdjust},
    },
    skill::{
        buff_act::{self, registry::BuffActKind},
        rule::output::{BattleCommand, RuleOp},
    },
};

pub fn max_hp_rule_op(
    managers: &BattleManagers,
    feature: &ActiveBuffFeature,
    amount_delta: i32,
) -> Option<RuleOp> {
    added_max_hp_rule_op(managers, feature, amount_delta, HpCommand::AdjustMax)
}

fn replacement_added_max_hp_rule_op(
    managers: &BattleManagers,
    feature: &ActiveBuffFeature,
    amount_delta: i32,
) -> Option<RuleOp> {
    added_max_hp_rule_op(managers, feature, amount_delta, HpCommand::RestoreMax)
}

fn added_max_hp_rule_op(
    managers: &BattleManagers,
    feature: &ActiveBuffFeature,
    amount_delta: i32,
    command: fn(MaxHpAdjust) -> HpCommand,
) -> Option<RuleOp> {
    hp_permille(feature)?;
    if amount_delta == 0 {
        return None;
    }
    let after_permille = total_hp_permille(
        &managers.buff.active_features(&managers.hp),
        feature.owner_uid,
        None,
    );
    max_hp_adjustment(managers, feature, amount_delta, after_permille, command)
}

fn removed_max_hp_rule_op(
    managers: &BattleManagers,
    feature: &ActiveBuffFeature,
    amount_delta: i32,
) -> Option<RuleOp> {
    hp_permille(feature)?;
    if amount_delta == 0 {
        return None;
    }
    let replacement_uid = managers.buff.replacement_uid(
        feature.source_uid,
        feature.owner_uid,
        feature.buff_id,
        feature.buff_uid,
    );
    let after_permille = total_hp_permille(
        &managers.buff.active_features(&managers.hp),
        feature.owner_uid,
        replacement_uid,
    );
    let self_replaced = feature.source_uid == feature.owner_uid
        && positive_hp_permille(feature)
        && replacement_uid
            .and_then(|uid| managers.buff.snapshot(feature.owner_uid, uid))
            .is_some_and(|replacement| replacement.from_uid == Some(feature.source_uid));
    let command = if self_replaced || !positive_hp_permille(feature) {
        HpCommand::RemoveReplacedMax
    } else {
        HpCommand::AdjustMax
    };
    max_hp_adjustment(managers, feature, amount_delta, after_permille, command)
}

fn max_hp_adjustment(
    managers: &BattleManagers,
    feature: &ActiveBuffFeature,
    amount_delta: i32,
    after_permille: i32,
    command: fn(MaxHpAdjust) -> HpCommand,
) -> Option<RuleOp> {
    if !buff_act::is_kind(feature, BuffActKind::Attr) {
        return None;
    }
    let [_, raw_attr_id, permille] = feature.values.as_slice() else {
        return None;
    };
    if AttrId::from_raw(*raw_attr_id) != Some(AttrId::Hp) || amount_delta == 0 {
        return None;
    }
    let origin = buff_act::feature_command_origin(feature)?;
    let before_permille = after_permille.saturating_sub(permille.saturating_mul(amount_delta));
    let base_max = mode_adjusted_base_hp(managers, feature.owner_uid);
    let delta = scaled_hp(base_max, after_permille) - scaled_hp(base_max, before_permille);
    (delta != 0).then_some(RuleOp::Command(BattleCommand::Hp(command(MaxHpAdjust {
        origin,
        source_uid: feature.source_uid,
        target_uid: feature.owner_uid,
        delta,
    }))))
}

fn total_hp_permille(
    features: &[ActiveBuffFeature],
    owner_uid: i64,
    excluded_buff_uid: Option<i64>,
) -> i32 {
    features
        .iter()
        .filter(|feature| {
            feature.owner_uid == owner_uid && Some(feature.buff_uid) != excluded_buff_uid
        })
        .filter_map(hp_permille)
        .sum()
}

pub(crate) fn preserved_max_hp_delta(managers: &BattleManagers, owner_uid: i64) -> i32 {
    let permille = total_hp_permille(
        &managers.buff.active_features(&managers.hp),
        owner_uid,
        None,
    );
    if permille == 0 {
        return 0;
    }
    scaled_hp(mode_adjusted_base_hp(managers, owner_uid), permille)
}

fn mode_adjusted_base_hp(managers: &BattleManagers, owner_uid: i64) -> i32 {
    managers.hp.base_max(owner_uid).saturating_add(
        managers
            .buff
            .buff_act_value(owner_uid, BuffActKind::Rouge2AttrToRole),
    )
}

pub(super) fn settle_mode_hp_change(
    managers: &BattleManagers,
    owner_uid: i64,
    flat_delta: i32,
    added: bool,
) -> i32 {
    let basis = mode_adjusted_base_hp(managers, owner_uid);
    let (before, after) = if added {
        (basis, basis.saturating_add(flat_delta))
    } else {
        (basis.saturating_sub(flat_delta), basis)
    };
    let permille = total_hp_permille(
        &managers.buff.active_features(&managers.hp),
        owner_uid,
        None,
    );
    flat_delta.saturating_add(scaled_hp(after, permille) - scaled_hp(before, permille))
}

pub(super) fn owner_attack_expiry_ops(
    managers: &BattleManagers,
    subscriber: &crate::engine::skill::subscriber::BuffActSubscriber,
    event: &crate::engine::event::payload::BattleEvent,
) -> Option<Vec<super::BuffActRuleOp>> {
    let crate::engine::event::payload::BattleEvent::SkillAction(action) = event else {
        return Some(Vec::new());
    };
    if action.phase != crate::engine::skill::action::SkillPhase::HitPassives
        || action.source_uid != subscriber.owner_uid
        || !action.is_attack
        || !managers
            .catalog()
            .buff_expires_after_owner_attack(subscriber.buff_id)
    {
        return Some(Vec::new());
    }
    Some(vec![super::BuffActRuleOp::subscriber_from_owner(
        super::owner_attack_expiry::expire(subscriber)?,
    )])
}

pub fn transaction_rule_ops(
    managers: &BattleManagers,
    event: &crate::engine::event::payload::BattleEvent,
) -> Vec<(ActiveBuffFeature, RuleOp)> {
    let owns_refresh_markers = match event {
        crate::engine::event::payload::BattleEvent::BuffChanged(change) => {
            change.after_amount > change.before_amount
                && !managers
                    .buff
                    .command_owns_attribute_refresh_markers(change.buff_id)
        }
        _ => true,
    };
    super::attribute_transaction_rule_ops(
        managers,
        event,
        BuffActKind::Attr,
        match event {
            crate::engine::event::payload::BattleEvent::BuffRemoved(_) => removed_max_hp_rule_op,
            crate::engine::event::payload::BattleEvent::BuffAdded(change)
                if change.source_uid == change.target_uid
                    && change.replaced_buff_id.is_some_and(|replaced_buff_id| {
                        let rate = |buff_id| managers.buff.configured_attr_hp_permille(buff_id);
                        rate(change.buff_id).is_some_and(|added| {
                            rate(replaced_buff_id)
                                .is_some_and(|replaced| added > 0 && added <= replaced)
                        })
                    }) =>
            {
                replacement_added_max_hp_rule_op
            }
            _ => max_hp_rule_op,
        },
        owns_refresh_markers,
    )
}

fn positive_hp_permille(feature: &ActiveBuffFeature) -> bool {
    hp_permille(feature).is_some() && feature.values.get(2).is_some_and(|permille| *permille > 0)
}

fn hp_permille(feature: &ActiveBuffFeature) -> Option<i32> {
    if !buff_act::is_kind(feature, BuffActKind::Attr) {
        return None;
    }
    let [_, raw_attr_id, permille] = feature.values.as_slice() else {
        return None;
    };
    (AttrId::from_raw(*raw_attr_id) == Some(AttrId::Hp))
        .then_some(permille.saturating_mul(feature.amount))
}

fn scaled_hp(base_max: i32, permille: i32) -> i32 {
    ((i64::from(base_max) * i64::from(permille)) / 1000) as i32
}

#[cfg(test)]
mod tests;
