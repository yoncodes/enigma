use sonettobuf::{ActEffect, Fight, FightEntityInfo, FightTeam};

use super::*;

#[test]
fn paid_rank_up_import_preserves_debit_order_and_rejects_ambiguous_casts() {
    crate::init_test_config();
    let data = config::configs::get();
    let uid = 10;
    let skill_id = 30650243;
    let fight = Fight {
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(uid),
                passive_skill: vec![skill_id],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pair = |cost: i32, position, rank_up_skill| {
        [
            ActEffect {
                effect_type: Some(EffectType::Powerchange as i32),
                config_effect: Some(EUREKA_POWER),
                effect_num: Some(-cost),
                target_id: Some(uid),
                ..Default::default()
            },
            ActEffect {
                effect_type: Some(EffectType::Cardlevelchange as i32),
                config_effect: Some(PAID_RANK_UP),
                effect_num: Some(rank_up_skill),
                target_id: Some(position),
                entity: Some(FightEntityInfo {
                    uid: Some(uid),
                    ..Default::default()
                }),
                ..Default::default()
            },
        ]
    };
    let cast = FightStep {
        act_id: Some(skill_id),
        from_id: Some(uid),
        act_effect: [pair(2, 10, 30650222), pair(3, 3, 30650213)].concat(),
        ..Default::default()
    };
    let wrapped = FightStep {
        act_effect: vec![ActEffect {
            fight_step: Some(cast.clone()),
            ..Default::default()
        }],
        ..Default::default()
    };
    let catalog = SkillEffectCatalog::from_fight(data, &fight);
    let parsed = &catalog.get(skill_id).unwrap().slots[1].behavior;
    let rule = ConfiguredRuleKey::new(
        parsed.effect_id,
        parsed.slot,
        behavior::registry::find(parsed).unwrap().key,
    );
    let choice = |hand_index, cost, next_skill_id| PaidCardRankChoice {
        rule,
        producer_id: skill_id,
        owner_uid: uid,
        hand_index,
        cost,
        next_skill_id,
    };
    let no_paid_upgrade = FightStep {
        act_effect: Vec::new(),
        ..cast.clone()
    };
    assert_eq!(
        choices(&catalog, &[no_paid_upgrade, wrapped.clone()]),
        [choice(9, 2, 30650222), choice(2, 3, 30650213)]
    );
    let mut unmatched_debit = cast.clone();
    unmatched_debit.act_effect[2].target_id = Some(uid + 1);
    assert!(choices(&catalog, &[unmatched_debit]).is_empty());
    assert!(choices(&catalog, &[wrapped, cast]).is_empty());
}
