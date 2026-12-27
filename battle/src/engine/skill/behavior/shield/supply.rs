use super::*;

pub(in crate::engine::skill::behavior) struct Handler;

impl BehaviorHandler for Handler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        arguments(behavior).is_some()
    }

    fn unsupported_args(behavior: &ParsedBehavior) -> bool {
        let [buff_id, attr, amount_rate, cap_rate, mode @ ..] = behavior.args.as_slice() else {
            return false;
        };
        behavior.raw_arity == behavior.args.len()
            && *buff_id > 0
            && AttrId::from_raw(*attr).is_some()
            && *amount_rate > 0
            && *cap_rate > 0
            && matches!(mode, [] | [1])
    }

    fn references(behavior: &ParsedBehavior) -> RuleReferences {
        RuleReferences {
            buffs: behavior.arg(0).into_iter().collect(),
            ..Default::default()
        }
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let (buff_id, amount_attr, amount_rate, rate) = arguments(behavior)?;
        Some(vec![RuleOp::Command(BattleCommand::Shield(
            ShieldCommand {
                origin: super::super::command_origin(behavior)?,
                source_uid: context.source_uid,
                target_uid: context.target_uid,
                buff_id,
                attribute_owner: crate::engine::manager::shield::ShieldAttributeOwner::Source,
                amount_attr,
                amount_rate,
                multiplier_bonus: None,
                cap: ShieldCap::Original { rate },
                scope: ShieldScope::Entity,
                carrier_uid: ShieldCarrierUid::Definition,
                carrier_duration: ShieldCarrierDuration::Preserve,
            },
        ))])
    }
}

fn arguments(behavior: &ParsedBehavior) -> Option<(i32, AttrId, i32, i32)> {
    let [buff_id, attr, amount_rate, cap_rate] = behavior.args.as_slice() else {
        return None;
    };
    let attr = AttrId::from_raw(*attr)?;
    (behavior.raw_arity == 4
        && *buff_id > 0
        && matches!(attr, AttrId::RealityDef | AttrId::CurrentHp)
        && *amount_rate > 0
        && *cap_rate > 0)
        .then_some((*buff_id, attr, *amount_rate, *cap_rate))
}
