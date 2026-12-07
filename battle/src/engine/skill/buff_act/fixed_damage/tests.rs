use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

use crate::engine::{
    fight::versions::FightVersion,
    manager::BattleManagers,
    runtime::{determinism::RoundDeterminism, drain},
    skill::{
        action::{SkillInvocation, SkillRequest, SkillTarget},
        effect::{SkillEffectCatalog, slot::ParsedSkillEffect},
        rule::output::RuleOp,
        target::{TargetContext, TargetPool},
    },
};

#[test]
fn counted_fixed_damage_reaches_the_shield_before_its_charge_is_removed() {
    crate::test_support::init_config();
    let unit = |uid, team_type| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(1_000),
        attr: Some(HeroAttribute {
            hp: Some(1_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let skill_id = 901400211;
    let mut catalog = SkillEffectCatalog::default();
    catalog.insert(ParsedSkillEffect {
        skill_id,
        slots: Vec::new(),
    });
    catalog.insert_damage_rate(skill_id, 1_000);
    catalog.insert_logic_target(skill_id, 201);
    let mut cast = SkillInvocation::from(SkillRequest {
        source_uid: 10,
        skill_id,
    });
    cast.target = SkillTarget::Explicit(-1);

    let carrier = 7_253_201;
    let fight = Fight {
        version: Some(FightVersion::V7.as_i32()),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                buffs: vec![BuffInfo {
                    uid: Some(100),
                    buff_id: Some(carrier),
                    count: Some(1),
                    from_uid: Some(10),
                    ..Default::default()
                }],
                ..unit(10, 1)
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![unit(-1, 2)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    managers.hp.set_shield(-1, 100);

    drain::run(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        [RuleOp::Skill(cast)],
    )
    .unwrap();

    assert_eq!(managers.hp.shield(-1), 99);
    assert!(!managers.buff.has_buff_id(10, carrier));
}
