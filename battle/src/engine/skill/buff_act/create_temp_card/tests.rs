use crate::engine::{
    manager::{
        BattleManagers,
        card::{CARD_PLAY_ORIGIN, CardCommand},
    },
    runtime::{determinism::RoundDeterminism, drain},
    skill::{
        effect::SkillEffectCatalog,
        target::{TargetContext, TargetPool},
    },
};
use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

#[test]
fn next_round_precast_composes_two_preparation_instances() {
    crate::test_support::init_config();
    let preparation = |uid| BuffInfo {
        uid: Some(uid),
        buff_id: Some(30770122),
        from_uid: Some(10),
        duration: Some(1),
        layer: Some(1),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                model_id: Some(3077),
                team_type: Some(1),
                current_hp: Some(1000),
                attr: Some(HeroAttribute {
                    hp: Some(1000),
                    ..Default::default()
                }),
                skill_group1: vec![30770114, 30770115, 30770116],
                buffs: vec![preparation(11), preparation(12)],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    drain::run_round_start_card_event(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &[10],
    )
    .unwrap();

    let [precast] = managers.card.hand() else {
        panic!("expected one composed card");
    };
    assert_eq!(precast.uid, Some(10));
    assert_eq!(precast.hero_id, Some(3077));
    assert_eq!(precast.skill_id, Some(30770115));
    assert_eq!(precast.temp_card, Some(false));
    assert_eq!(managers.buff.buff_id_amount(10, 30770122), 0);
    let expected = precast.clone();
    managers.begin_round();
    let expired = managers
        .execute_card(CardCommand::ExpireTemporary {
            origin: CARD_PLAY_ORIGIN,
        })
        .unwrap();
    assert!(expired.expired_indices.is_empty());
    assert_eq!(managers.card.hand(), &[expected]);
}
