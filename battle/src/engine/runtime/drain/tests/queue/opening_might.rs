use super::*;

#[test]
fn opening_might_applies_to_the_subscribed_cast_only() {
    use sonettobuf::HeroSpAttribute;

    crate::test_support::init_config();
    let skills = [31470111, 31470131];
    let attacker = |uid, passive_skill| FightEntityInfo {
        uid: Some(uid),
        position: Some(uid as i32),
        current_hp: Some(10_000),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            attack: Some(1_000),
            ..Default::default()
        }),
        skill_group1: skills.to_vec(),
        passive_skill,
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![attacker(1, vec![31470152]), attacker(2, Vec::new())],
            assist_boss: Some(attacker(3, vec![1303017])),
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    for skill_id in skills {
        catalog.insert(ParsedSkillEffect {
            skill_id,
            slots: Vec::new(),
        });
        catalog.insert_damage_rate(skill_id, 1_000);
        catalog.insert_logic_target(skill_id, 1);
    }
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut determinism = RoundDeterminism::default();
    for uid in [1, 2, 3] {
        managers.attribute.override_sp(
            uid,
            &HeroSpAttribute {
                normal_skill_rate: Some(200),
                clutch: Some(300),
                ..Default::default()
            },
        );
    }

    for (source_uid, skill_id, expected) in [
        (1, skills[0], 1_500),
        (1, skills[1], 1_500),
        (2, skills[0], 1_200),
        (2, skills[1], 1_300),
        (3, skills[0], 1_200),
    ] {
        let mut invocation: SkillInvocation = SkillRequest {
            source_uid,
            skill_id,
        }
        .into();
        invocation.mode = SkillExecutionMode::Active;
        invocation.target = SkillTarget::Explicit(-1);
        let before = managers.hp.current(-1);
        run_action(
            BattleAccess::new(
                &mut managers,
                &pool,
                &catalog,
                &mut determinism,
                TargetContext::default(),
            ),
            [],
            None,
            invocation,
        )
        .unwrap();
        assert_eq!(
            before - managers.hp.current(-1),
            expected,
            "damage from {source_uid} casting {skill_id}"
        );
    }
}
