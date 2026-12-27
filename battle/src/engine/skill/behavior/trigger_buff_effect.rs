use crate::engine::{
    event::kind::EventKind,
    skill::{
        behavior::{BehaviorOpContext, registry::BehaviorHandler},
        buff_act::{self, random_buff_by_caster_damage, registry::BuffActKind},
        effect::ParsedBehavior,
        rule::{RuleReferences, output::RuleOp},
    },
};

pub(crate) struct Handler;

pub(crate) fn supports(behavior: &ParsedBehavior) -> bool {
    matches!(
        behavior.args.as_slice(),
        [buff_id, trigger_count] if *buff_id > 0 && *trigger_count > 0
    )
}

fn references(behavior: &ParsedBehavior) -> RuleReferences {
    let mut refs = RuleReferences::default();
    if let [buff_id, trigger_count] = behavior.args.as_slice()
        && *buff_id > 0
        && *trigger_count > 0
    {
        refs.buffs.push(*buff_id);
    }
    refs
}

impl BehaviorHandler for Handler {
    const VALIDATES_ARGUMENTS: bool = true;

    fn supports(behavior: &ParsedBehavior) -> bool {
        supports(behavior)
    }

    fn references(behavior: &ParsedBehavior) -> RuleReferences {
        references(behavior)
    }

    fn emit_ops(context: BehaviorOpContext<'_>, behavior: &ParsedBehavior) -> Option<Vec<RuleOp>> {
        let [buff_id, trigger_count] = behavior.args.as_slice() else {
            return None;
        };
        if *buff_id <= 0 || *trigger_count <= 0 {
            return None;
        }
        if context.managers.hp.current(context.target_uid) <= 0 {
            return Some(Vec::new());
        }
        let matching_features: Vec<_> = context
            .managers
            .buff
            .active_features_where(&context.managers.hp, |_, _, _| true)
            .into_iter()
            .filter(|feature| {
                feature.owner_uid == context.target_uid
                    && feature.buff_id == *buff_id
                    && feature.source_uid == context.source_uid
            })
            .collect();
        let mut ops = Vec::new();
        for feature in matching_features {
            let subscriber = buff_act::subscriber_from_feature(feature, EventKind::TargetAttacked)?;
            if !buff_act::subscriber_is_kind(&subscriber, BuffActKind::RandomBuffByCasterDamage) {
                return None;
            }
            for _ in 0..*trigger_count {
                ops.extend(random_buff_by_caster_damage::trigger_once(
                    context.determinism,
                    &subscriber,
                )?);
            }
        }
        Some(ops)
    }
}

#[cfg(test)]
mod tests {
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

    use super::*;
    use crate::engine::{
        manager::{BattleManagers, buff::BuffCommand},
        runtime::determinism::RoundDeterminism,
        skill::{
            action::{SkillModifiers, SkillPhase},
            behavior::{classify::BehaviorKind, registry},
            rule::output::{BattleCommand, RuleOp},
            target::{TargetContext, TargetPool},
        },
    };

    fn fight_with_spotlight(target_hp: i32, spotlight_from_uid: Option<i64>) -> Fight {
        let buffs = spotlight_from_uid
            .map(|from_uid| {
                vec![BuffInfo {
                    buff_id: Some(31110141),
                    uid: Some(1064),
                    from_uid: Some(from_uid),
                    duration: Some(1),
                    ..Default::default()
                }]
            })
            .unwrap_or_default();
        Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3111),
                    current_hp: Some(1000),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-1),
                    current_hp: Some(target_hp),
                    buffs,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn trigger_buff_effect_validates_arguments_and_references() {
        crate::test_support::init_config();
        let def = registry::find_key(60155, "TriggerBuffEffect").unwrap();
        assert_eq!(def.kind, BehaviorKind::TriggerBuffEffect);
        assert_eq!(def.phase, SkillPhase::AfterDamage);

        let valid = ParsedBehavior::new(60155, "TriggerBuffEffect", vec![31110141, 2]);
        assert!(Handler::supports(&valid));
        assert_eq!(Handler::references(&valid).buffs, vec![31110141]);

        let zero_count = ParsedBehavior::new(60155, "TriggerBuffEffect", vec![31110141, 0]);
        assert!(!Handler::supports(&zero_count));

        let wrong_arity = ParsedBehavior::new(60155, "TriggerBuffEffect", vec![31110141]);
        assert!(!Handler::supports(&wrong_arity));
    }

    #[test]
    fn trigger_buff_effect_triggers_spotlight_n_times_for_applier() {
        crate::test_support::init_config();
        let fight = fight_with_spotlight(1000, Some(10));
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        let behavior = ParsedBehavior::new(60155, "TriggerBuffEffect", vec![31110141, 3]);
        let mut modifiers = SkillModifiers::default();
        let mut determinism = RoundDeterminism::default();
        let mut target_context = TargetContext::default();

        let ops = Handler::emit_ops(
            BehaviorOpContext {
                modifiers: &mut modifiers,
                source_uid: 10,
                source_team: 1,
                target_uid: -1,
                active_skill_id: 31110123,
                managers: &managers,
                pool: &pool,
                determinism: &mut determinism,
                target: &mut target_context,
                event: None,
                transfer_count: 0,
            },
            &behavior,
        )
        .unwrap();

        let markers: Vec<_> = ops
            .iter()
            .filter_map(|op| match op {
                RuleOp::BuffFeatureMarker(marker) => Some(marker),
                _ => None,
            })
            .collect();
        let grants: Vec<_> = ops
            .iter()
            .filter_map(|op| match op {
                RuleOp::Command(BattleCommand::Buff(BuffCommand::Grant(grant))) => Some(grant),
                _ => None,
            })
            .collect();

        assert_eq!(markers.len(), 3);
        assert_eq!(grants.len(), 3);
        for grant in grants {
            assert_eq!(grant.source_uid, 10);
            assert_eq!(grant.target_uid, -1);
            assert!(matches!(grant.buff_id, 4081 | 31110143 | 4150001));
        }
    }

    #[test]
    fn trigger_buff_effect_is_noop_when_absent_dead_or_other_applier() {
        crate::test_support::init_config();
        let behavior = ParsedBehavior::new(60155, "TriggerBuffEffect", vec![31110141, 2]);

        for (target_hp, from_uid) in [(1000, None), (0, Some(10)), (1000, Some(99))] {
            let fight = fight_with_spotlight(target_hp, from_uid);
            let managers = BattleManagers::seeded(&fight);
            let pool = TargetPool::from_fight(&fight);
            let mut modifiers = SkillModifiers::default();
            let mut determinism = RoundDeterminism::default();
            let mut target_context = TargetContext::default();

            let ops = Handler::emit_ops(
                BehaviorOpContext {
                    modifiers: &mut modifiers,
                    source_uid: 10,
                    source_team: 1,
                    target_uid: -1,
                    active_skill_id: 31110122,
                    managers: &managers,
                    pool: &pool,
                    determinism: &mut determinism,
                    target: &mut target_context,
                    event: None,
                    transfer_count: 0,
                },
                &behavior,
            )
            .unwrap();
            assert!(ops.is_empty());
        }
    }
}
