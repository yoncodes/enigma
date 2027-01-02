use crate::engine::{
    entity::attr::AttrId,
    manager::{
        BattleManagers,
        buff::{ActiveBuffFeature, BuffGrant, BuffManager, SharedAttributeGrant},
        hp::{HpCommand, MaxHpAdjust},
    },
    skill::{
        buff_act::{self, registry::BuffActKind},
        rule::output::{BattleCommand, RuleOp},
    },
};

const ACT_ID: i32 = 834;

pub(crate) fn shared_critical_grant(
    managers: &BattleManagers,
    grant: BuffGrant,
) -> Option<SharedAttributeGrant> {
    let catalog = managers.catalog();
    let row = catalog.game_data().skill_buff.get(grant.buff_id)?;
    let (act, _) = row.features.split_once('#')?;
    if catalog.buff_act_definition(act.trim().parse().ok()?)?.kind != BuffActKind::EachChangeAttr {
        return None;
    }
    let features = managers.buff.definition_features(grant.buff_id);
    let [feature] = features.as_slice() else {
        return None;
    };
    let [_, source, 0, target, rate] = feature.values.as_slice() else {
        return None;
    };
    if !buff_act::is_kind(feature, BuffActKind::EachChangeAttr)
        || AttrId::from_raw(*source) != Some(AttrId::CriticalDmg)
        || AttrId::from_raw(*target) != Some(AttrId::CriticalDmg)
        || *rate <= 0
    {
        return None;
    }
    let source_uid = if grant.source_uid != 0 {
        grant.source_uid
    } else {
        grant.target_uid
    };
    let attr = AttrId::CriticalDmg;
    let previous = managers
        .buff
        .prior_self_share(source_uid, grant.buff_id, attr);
    let basis = managers
        .origin_attribute(source_uid, attr)
        .saturating_sub(previous);
    let value = scale_attribute(basis, *rate);
    Some(SharedAttributeGrant {
        grant,
        attr_snapshots: vec![(grant.target_uid, AttrId::CriticalDmg, value)],
        relation: None,
    })
}

fn scale_attribute(value: i32, rate: i32) -> i32 {
    (i64::from(value) * i64::from(rate) / 1000).clamp(i64::from(i32::MIN), i64::from(i32::MAX))
        as i32
}

pub(crate) fn definition_snapshot(
    managers: &BattleManagers,
    buff_id: i32,
    source_uid: i64,
    target_uid: i64,
) -> Vec<(i64, AttrId, i32)> {
    let mut snapshots = Vec::<(i64, AttrId, i32)>::new();
    for feature in managers
        .buff
        .definition_features(buff_id)
        .into_iter()
        .filter(|feature| buff_act::is_kind(feature, BuffActKind::EachChangeAttr))
    {
        let [_, source_attr, source_rate, target_attr, target_rate] = feature.values.as_slice()
        else {
            continue;
        };
        for (owner_uid, basis_uid, raw_attr, rate) in [
            (source_uid, target_uid, *source_attr, *source_rate),
            (target_uid, source_uid, *target_attr, *target_rate),
        ] {
            let Some(attr) = AttrId::from_raw(raw_attr) else {
                continue;
            };
            if rate == 0 || attr == AttrId::Hp {
                continue;
            }
            let value = scale_attribute(managers.origin_attribute(basis_uid, attr), rate);
            match snapshots.iter_mut().find(|(known_owner, known_attr, _)| {
                *known_owner == owner_uid && *known_attr == attr
            }) {
                Some((_, _, known)) => *known = known.saturating_add(value),
                None => snapshots.push((owner_uid, attr, value)),
            }
        }
    }
    snapshots
}

pub(crate) fn seed(managers: &mut BattleManagers) {
    for (buff_uid, buff_id, source_uid, target_uid) in managers.buff.each_change_attr_sources() {
        let snapshots = definition_snapshot(managers, buff_id, source_uid, target_uid);
        managers.buff.commit_attr_snapshots(buff_uid, &snapshots);
    }
}

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [source_attr, source_rate, target_attr, target_rate]
        if AttrId::from_raw(*source_attr).is_some_and(|attr| *source_rate == 0 || (supported_attr(attr) && (attr != AttrId::Hp || (*target_attr == AttrId::Hp.id() && *target_rate > 0))))
            && *source_rate >= 0
            && AttrId::from_raw(*target_attr).is_some_and(supported_attr)
            && *target_rate >= 0)
}

fn supported_attr(attr: AttrId) -> bool {
    matches!(
        attr,
        AttrId::Hp
            | AttrId::Attack
            | AttrId::RealityDef
            | AttrId::MentalDef
            | AttrId::CriticalRate
            | AttrId::CriticalDmg
    )
}

pub(crate) fn attribute_delta(
    buff_uid: i64,
    owner_uid: i64,
    amount: i32,
    attr_id: AttrId,
    buffs: &BuffManager,
) -> i32 {
    buffs
        .attr_snapshot(buff_uid, owner_uid, attr_id)
        .unwrap_or_default()
        .saturating_mul(amount)
}

fn max_hp_rule_ops(
    managers: &BattleManagers,
    feature: &ActiveBuffFeature,
    amount_delta: i32,
) -> Vec<RuleOp> {
    let [_, source_attr, source_rate, target_attr, target_rate] = feature.values.as_slice() else {
        return Vec::new();
    };
    if !buff_act::is_kind(feature, BuffActKind::EachChangeAttr) {
        return Vec::new();
    }
    if *source_attr != AttrId::Hp.id() || *source_rate == 0 || *target_attr != AttrId::Hp.id() {
        return max_hp_rule_op(managers, feature, amount_delta)
            .into_iter()
            .collect();
    }
    let Some(origin) = buff_act::feature_command_origin(feature) else {
        return Vec::new();
    };
    if amount_delta == 0 || feature.source_uid == feature.owner_uid || feature.source_uid == 0 {
        return Vec::new();
    }
    // Both amounts are planned before either HP mutation. A removal must
    // release the original grant even if the other party's Max HP changed.
    [
        (feature.source_uid, feature.owner_uid, *source_rate),
        (feature.owner_uid, feature.source_uid, *target_rate),
    ]
    .into_iter()
    .filter_map(|(target_uid, source_uid, rate)| {
        let delta = if amount_delta < 0 {
            let grant = managers.hp.shared_max(feature.buff_uid, target_uid);
            let previous = feature.amount - amount_delta;
            (i64::from(grant) * i64::from(amount_delta) / i64::from(previous)) as i32
        } else {
            scale_attribute(managers.hp.max_without_capacity(source_uid), rate)
                .saturating_mul(amount_delta)
        };
        (delta != 0).then_some(RuleOp::Command(BattleCommand::Hp(
            HpCommand::AdjustSharedMax {
                buff_uid: feature.buff_uid,
                adjustment: MaxHpAdjust {
                    origin,
                    source_uid,
                    target_uid,
                    delta,
                },
            },
        )))
    })
    .collect()
}

fn max_hp_rule_op(
    managers: &BattleManagers,
    feature: &ActiveBuffFeature,
    amount_delta: i32,
) -> Option<RuleOp> {
    if !buff_act::is_kind(feature, BuffActKind::EachChangeAttr) || amount_delta == 0 {
        return None;
    }
    let [_, _, _, raw_attr, permille] = feature.values.as_slice() else {
        return None;
    };
    if AttrId::from_raw(*raw_attr) != Some(AttrId::Hp) {
        return None;
    }
    let source_uid = if feature.source_uid != 0 {
        feature.source_uid
    } else {
        feature.owner_uid
    };
    let delta = (i128::from(managers.hp.max_without_capacity(source_uid)) * i128::from(*permille)
        / 1000
        * i128::from(amount_delta))
    .clamp(i128::from(i32::MIN), i128::from(i32::MAX)) as i32;
    let adjust = MaxHpAdjust {
        origin: buff_act::feature_command_origin(feature)?,
        source_uid,
        target_uid: feature.owner_uid,
        delta,
    };
    let hp = if lends_hp(feature, source_uid) {
        HpCommand::AdjustCapacity(adjust)
    } else {
        HpCommand::AdjustMax(adjust)
    };
    (delta != 0).then_some(RuleOp::Command(BattleCommand::Hp(hp)))
}

fn lends_hp(feature: &ActiveBuffFeature, source_uid: i64) -> bool {
    matches!(
        feature.values.as_slice(),
        [ACT_ID, source, 0, target, 100]
            if *source == AttrId::Hp.id() && *target == AttrId::Hp.id()
    ) && source_uid != feature.owner_uid
}

pub fn transaction_rule_ops(
    managers: &BattleManagers,
    event: &crate::engine::event::payload::BattleEvent,
) -> Vec<(ActiveBuffFeature, RuleOp)> {
    super::attribute_transaction_rule_ops(
        managers,
        event,
        BuffActKind::EachChangeAttr,
        max_hp_rule_ops,
        false,
    )
}
