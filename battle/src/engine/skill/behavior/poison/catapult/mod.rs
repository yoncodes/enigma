use crate::engine::{
    manager::buff::{BuffChildUidReservation, BuffCommand, BuffGrantChild},
    skill::{
        behavior::{BehaviorOpContext, classify::BehaviorKind, registry},
        effect::ParsedBehavior,
        rule::{
            CommandOrigin, ConfiguredRuleKey, RuleDomain,
            output::{BattleCommand, RuleOp},
        },
    },
};

pub struct CatapultSpec {
    pub rule: ConfiguredRuleKey,
    pub hop_count: usize,
    pub initial_instances: i32,
    pub hop_instances: i32,
    reserved_children: i32,
    buff_id: i32,
}

impl CatapultSpec {
    pub fn parse(behavior: &ParsedBehavior) -> Option<Self> {
        let definition = registry::find(behavior)?;
        if definition.kind != BehaviorKind::CatapultBuff {
            return None;
        }
        if !behavior.raw_args.is_empty() && behavior.raw_args.len() != 6 {
            return None;
        }
        let &[
            reserved_children,
            duration,
            hop_count,
            buff_id,
            hop_instances,
            initial_instances,
        ] = behavior.args.as_slice()
        else {
            return None;
        };
        if reserved_children <= 0
            || duration <= 0
            || initial_instances <= 0
            || buff_id <= 0
            || hop_instances <= 0
        {
            return None;
        }
        Some(Self {
            rule: ConfiguredRuleKey::new(behavior.effect_id, behavior.slot, definition.key),
            hop_count: usize::try_from(hop_count).ok()?,
            initial_instances,
            hop_instances,
            reserved_children,
            buff_id,
        })
    }
}

pub(super) fn emit(
    context: &mut BehaviorOpContext<'_>,
    behavior: &ParsedBehavior,
) -> Option<Vec<RuleOp>> {
    let spec = CatapultSpec::parse(behavior)?;
    let origin = CommandOrigin {
        key: spec.rule.definition,
        domain: RuleDomain::Behavior,
    };
    let mut current = context.target_uid;
    let mut deliveries = vec![(current, spec.initial_instances)];
    let enemies = context
        .pool
        .enemies(context.source_uid, false)
        .iter()
        .filter(|entity| context.managers.hp.current(entity.uid) > 0)
        .map(|entity| entity.uid)
        .collect::<Vec<_>>();
    let observed = context
        .determinism
        .take_catapult_choice(spec.rule, context.source_uid, current)
        .filter(|hops| {
            hops.len() == spec.hop_count
                && hops
                    .iter()
                    .copied()
                    .zip(std::iter::once(current).chain(hops.iter().copied()))
                    .all(|(target, previous)| target != previous && enemies.contains(&target))
        });
    for hop in 0..spec.hop_count {
        let candidates = enemies
            .iter()
            .copied()
            .filter(|uid| *uid != current)
            .collect::<Vec<_>>();
        let Some(index) = context.determinism.lua_random_index(candidates.len()) else {
            break;
        };
        current = observed
            .as_ref()
            .map_or(candidates[index], |uids| uids[hop]);
        deliveries.push((current, spec.hop_instances));
    }

    let mut ops = Vec::new();
    for &(target_uid, instances) in &deliveries {
        ops.push(RuleOp::Command(BattleCommand::Buff(
            BuffCommand::ReserveChildUids(BuffChildUidReservation {
                origin,
                target_uid,
                count: spec.reserved_children,
            }),
        )));
        ops.extend((0..instances).map(|_| {
            RuleOp::Command(BattleCommand::Buff(BuffCommand::GrantChild(
                BuffGrantChild {
                    origin,
                    source_uid: context.source_uid,
                    target_uid,
                    buff_id: spec.buff_id,
                    amount: None,
                    params: None,
                    act_info: None,
                },
            )))
        }));
    }
    ops.extend(
        deliveries
            .into_iter()
            .enumerate()
            .map(|(index, (target_uid, instances))| {
                RuleOp::EffectMarker(
                    crate::engine::skill::rule::output::EffectMarker::new(
                        target_uid,
                        sonettobuf::effect_type_enum::EffectType::Catapultbuff as i32,
                        (index + 1) as i32,
                        0,
                    )
                    .with_reserve_id(i64::from(instances)),
                )
            }),
    );
    Some(ops)
}

#[cfg(test)]
mod tests;
