use super::*;
use crate::engine::manager::conduit::ConduitChange;

#[test]
fn round_start_thresholds_settle_after_conduit_reset() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    model_id: Some(3095),
                    team_type: Some(1),
                    position: Some(1),
                    current_hp: Some(100),
                    passive_skill: vec![30950165],
                    buffs: vec![BuffInfo {
                        uid: Some(30),
                        buff_id: Some(30950113),
                        from_uid: Some(10),
                        layer: Some(16),
                        duration: Some(3),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    model_id: Some(3149),
                    team_type: Some(1),
                    position: Some(2),
                    current_hp: Some(100),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut managers = BattleManagers::seeded(&fight);
    let (round, _, _, _) = run_round_start_after_ai_split(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext {
            current_round: 2,
            ..Default::default()
        },
        &[],
        0,
    )
    .unwrap();
    let reset = round
        .outcomes
        .iter()
        .position(|outcome| {
            matches!(
                outcome,
                RuleOutcome::Conduit(ConduitChange::PowersReset { team: 1 })
            )
        })
        .unwrap();
    let first_grant = round
        .outcomes
        .iter()
        .position(|outcome| {
            matches!(
                outcome,
                RuleOutcome::Buff(change)
                    if change.change.added.as_ref().is_some_and(|grant| {
                        matches!(grant.buff.buff_id, Some(30950132 | 30950142))
                    })
            )
        })
        .unwrap();
    assert!(reset < first_grant);
    for uid in [10, 11] {
        assert!(managers.buff.has_buff_id(uid, 30950132));
        assert!(managers.buff.has_buff_id(uid, 30950142));
    }
}
