use crate::engine::{
    manager::{BattleManagers, qte::QteCommand},
    runtime::determinism::RoundDeterminism,
    skill::{
        behavior::{BehaviorOpContext, classify::BehaviorKind, registry::BehaviorHandler},
        condition::conditions_match,
        effect::{ParsedBehavior, SkillEffectCatalog},
        rule::{
            RuleReferences,
            output::{BattleCommand, RuleOp},
        },
        target::{TargetContext, TargetPool, TargetResolver},
    },
};

pub(crate) struct CreateEnergyHandler;
pub(crate) struct ReplaceSkillHandler;

pub fn supports_create_qte_energy(behavior: &ParsedBehavior) -> bool {
    behavior.raw_arity == 2
        && matches!(
            behavior.args.as_slice(),
            [energy_type, count] if *energy_type > 0 && *count > 0
        )
}

pub fn supports_replace_qte_skill(behavior: &ParsedBehavior) -> bool {
    behavior.raw_arity == 1 && matches!(behavior.args.as_slice(), [skill_id] if *skill_id > 0)
}

impl BehaviorHandler for CreateEnergyHandler {
    fn supports(behavior: &ParsedBehavior) -> bool {
        supports_create_qte_energy(behavior)
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let [energy_type, count] = behavior.args.as_slice() else {
            return None;
        };
        if *energy_type <= 0 || *count <= 0 {
            return None;
        }
        let origin = crate::engine::skill::behavior::command_origin(behavior)?;
        let team_type = context
            .pool
            .team_type(context.target_uid)
            .unwrap_or(context.source_team);
        Some(vec![RuleOp::Command(BattleCommand::Qte(
            QteCommand::AddEnergy {
                origin,
                team_type,
                energy_type: *energy_type,
                count: *count,
            },
        ))])
    }
}

impl BehaviorHandler for ReplaceSkillHandler {
    fn supports(behavior: &ParsedBehavior) -> bool {
        supports_replace_qte_skill(behavior)
    }

    fn references(behavior: &ParsedBehavior) -> RuleReferences {
        RuleReferences {
            skills: behavior
                .arg(0)
                .filter(|&skill_id| skill_id > 0)
                .into_iter()
                .collect(),
            ..RuleReferences::default()
        }
    }

    fn emit_ops(
        _context: BehaviorOpContext<'_>,
        _behavior: &ParsedBehavior,
    ) -> Option<Vec<RuleOp>> {
        Some(Vec::new())
    }
}

pub fn resolve_replaced_skill(
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    source_uid: i64,
    base_skill_id: i32,
    context: TargetContext,
) -> i32 {
    let mut candidate_passives = managers
        .entity
        .passive_skills(source_uid)
        .map(<[i32]>::to_vec)
        .unwrap_or_default();
    if let Some(group) = managers
        .entity
        .qte_skill_group(source_uid)
        .and_then(|group_id| managers.catalog().qte_skill_group(group_id))
    {
        for passive_id in [group.passive_id1, group.passive_id2] {
            if passive_id > 0 && !candidate_passives.contains(&passive_id) {
                candidate_passives.push(passive_id);
            }
        }
    }

    let mut determinism = RoundDeterminism::default();
    for passive_id in candidate_passives {
        let Some(effect) = catalog.get(passive_id) else {
            continue;
        };
        for slot in &effect.slots {
            if slot.behavior.spec.kind != BehaviorKind::ReplaceQteSkill {
                continue;
            }
            let Some(replacement_skill_id) = slot.behavior.arg(0).filter(|&id| id > 0) else {
                continue;
            };
            let resolved_targets = TargetResolver::resolve(
                &slot.condition_target,
                passive_id,
                source_uid,
                pool,
                &mut determinism,
                Some(managers),
                context,
            );
            let condition_targets = if resolved_targets.is_empty() {
                vec![source_uid]
            } else {
                resolved_targets
            };
            if conditions_match(
                &slot.conditions,
                source_uid,
                &condition_targets,
                Some(managers),
                pool,
                context,
            ) {
                return replacement_skill_id;
            }
        }
    }
    base_skill_id
}
