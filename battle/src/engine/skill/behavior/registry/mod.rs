use crate::engine::skill::{
    behavior::BehaviorOpContext,
    effect::{ParsedBehavior, SkillEffectCatalog, SkillEffectSlot},
    rule::{DefinitionKey, output::RuleOp},
};

#[macro_use]
mod schema;

mod definitions;
mod model;

pub(crate) use definitions::*;
pub use model::*;

pub(crate) fn emit_runtime_ops(
    definition: &BehaviorDefinition,
    context: BehaviorOpContext<'_>,
    slot: &SkillEffectSlot,
    catalog: &SkillEffectCatalog,
    condition_key: Option<DefinitionKey>,
) -> Option<Vec<RuleOp>> {
    (definition.emit_runtime_ops)(context, slot, catalog, condition_key)
}

/// Exact behavior support and dispatch boundary.
/// Missing definitions remain unsupported; callers must not infer a family or invoke a handler directly.
pub fn find(behavior: &ParsedBehavior) -> Option<&'static BehaviorDefinition> {
    find_key(behavior.spec.key.opcode, &behavior.spec.key.type_name)
        .filter(|definition| definition.kind == behavior.spec.kind)
}

pub fn find_key(opcode: i32, type_name: &str) -> Option<&'static BehaviorDefinition> {
    definitions().find(|definition| definition.key.matches(opcode, type_name))
}

pub fn definitions() -> impl Iterator<Item = &'static BehaviorDefinition> {
    definitions::GROUPS.iter().flat_map(|group| group.iter())
}

#[cfg(test)]
mod tests;
