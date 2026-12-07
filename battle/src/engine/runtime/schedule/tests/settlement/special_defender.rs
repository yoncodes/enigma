use super::*;

#[test]
fn living_special_defender_settles_poison_while_reserve_waits() {
    init_config();
    let defender = |uid| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        current_hp: Some(1_000),
        attr: Some(HeroAttribute {
            hp: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                current_hp: Some(1_000),
                attr: Some(HeroAttribute {
                    hp: Some(1_000),
                    attack: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![defender(-1)],
            sp_entitys: vec![defender(-2)],
            sub_entitys: vec![defender(-3)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let mut poison = |target_uid| {
        managers
            .execute_buff(BuffCommand::Grant(
                crate::engine::manager::buff::BuffGrant {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(1, "AddBuff"),
                    },
                    source_uid: 10,
                    target_uid,
                    buff_id: 30980145,
                    amount: None,
                    occurrences: 1,
                    child_uid_reservations: 0,
                },
            ))
            .unwrap()
            .change
            .added
            .unwrap()
            .buff
            .uid
            .unwrap()
    };
    let special_poison = poison(-2);
    let reserve_poison = poison(-3);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [], [30980145]);

    run_after_ai_round_end(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
    )
    .unwrap();

    assert!(managers.hp.current(-2) < 1_000);
    assert!(managers.buff.snapshot(-2, special_poison).is_none());
    assert_eq!(managers.hp.current(-3), 1_000);
    assert_eq!(
        managers
            .buff
            .snapshot(-3, reserve_poison)
            .and_then(|buff| buff.duration),
        Some(1)
    );
}

#[test]
fn living_special_defender_runs_its_small_round_end_summon() {
    use crate::engine::event::payload::EntityEntry;

    init_config();
    let defender = |uid, position| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(2),
        current_hp: Some(1_000),
        position: Some(position),
        attr: Some(HeroAttribute {
            hp: Some(1_000),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        battle_id: Some(9000261),
        defender: Some(FightTeam {
            entitys: vec![defender(-3, 1), defender(-4, 2), defender(-5, 3)],
            sp_entitys: vec![FightEntityInfo {
                passive_skill: vec![523004901],
                ..defender(-7, 0)
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let result = run_after_ai_round_end(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
    )
    .unwrap();

    let [target_uid] = result
        .events
        .iter()
        .filter_map(|event| match event {
            BattleEvent::EntityEntered {
                target_uid,
                entry: EntityEntry::Summoned,
            } => Some(*target_uid),
            _ => None,
        })
        .collect::<Vec<_>>()
        .try_into()
        .expect("one combat position is open");
    assert_eq!(managers.entity.model_id(target_uid), Some(900026102));
}
