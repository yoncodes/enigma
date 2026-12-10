use crate::engine::{
    entity::attr::AttrId,
    skill::{
        behavior::{BehaviorOpContext, registry::BehaviorHandler},
        effect::ParsedBehavior,
        rule::output::RuleOp,
    },
};

pub(super) struct Handler;

impl BehaviorHandler for Handler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        args(behavior).is_some()
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let (attr, rate) = args(behavior)?;
        let delta = context
            .managers
            .ex_point
            .get(context.source_uid)
            .saturating_mul(rate);
        if delta != 0 {
            context.modifiers.attack_attributes.push((attr, delta));
        }
        Some(Vec::new())
    }
}

fn args(behavior: &ParsedBehavior) -> Option<(AttrId, i32)> {
    let [attr, rate] = behavior.args.as_slice() else {
        return None;
    };
    if behavior.raw_arity != 2 || *rate <= 0 {
        return None;
    }
    let attr = AttrId::from_raw(*attr)?;
    matches!(attr, AttrId::DmgBonus | AttrId::IncantationMight).then_some((attr, *rate))
}
