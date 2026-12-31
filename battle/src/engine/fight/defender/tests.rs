use super::*;

#[test]
fn monster_hp_segments_count_template_entries_at_scaled_life() {
    crate::test_support::init_config();
    let monster = Defender::test_monster(110_310_009, -1, 1, 2).unwrap();
    let attr = monster.attr.unwrap();

    assert_eq!(attr.multi_hp_idx, Some(0));
    assert_eq!(attr.multi_hp_num, Some(3));
    assert_eq!(monster.current_hp, attr.hp);
    assert_ne!(attr.hp, Some(1_161_000));
}

#[test]
fn unseeded_boss_uses_instance_job_scaling() {
    crate::test_support::init_config();

    let boss = Defender::test_monster(30111001, -1, 1, 2).unwrap();
    assert_eq!(
        boss,
        Defender::build_monster(
            crate::catalog::BattleCatalog::new(crate::test_support::game_data()),
            30111001,
            -1,
            1,
            2,
        )
        .unwrap()
    );
    let attr = boss.attr.unwrap();

    assert_eq!(boss.current_hp, Some(67_680));
    assert_eq!(attr.hp, Some(67_680));
    assert_eq!(attr.attack, Some(1_696));
    assert_eq!(attr.defense, Some(1_000));
    assert_eq!(attr.mdefense, Some(736));
    assert_eq!(attr.technic, Some(210));
}

#[test]
fn monster_instance_afflatus_applies_to_opening_and_replacement_waves() {
    crate::test_support::init_config();

    for (battle_id, group, career) in [(120384100, 120384120, 1), (120384200, 120384220, 4)] {
        let setup = Defender::get(battle_id, 0).unwrap();
        assert!(
            setup
                .team
                .entitys
                .iter()
                .chain(&setup.team.sub_entitys)
                .all(|monster| monster.career == Some(career))
        );
        let (active, reserve) = Defender::build_wave_entities(group, 4, 2, 6).unwrap();
        assert_eq!((active.len(), reserve.len()), (4, 2));
        assert!(
            active
                .iter()
                .chain(&reserve)
                .all(|monster| monster.career == Some(career))
        );
    }

    let inherited = Defender::test_monster(101, -1, 1, 2).unwrap();
    assert_eq!(inherited.career, Some(2));
}

#[test]
fn monster_toughness_skill_contributes_its_configured_passive() {
    crate::test_support::init_config();

    let entity = Defender::test_monster(1_163_857_113, -1, 1, 2).unwrap();

    assert!(entity.passive_skill.contains(&116_362_200));
}

#[test]
fn monster_break_state_exists_only_with_configured_toughness() {
    crate::test_support::init_config();

    let without_toughness = Defender::test_monster(4_030_703, -1, 1, 2).unwrap();
    assert_eq!(without_toughness.toughness_value, None);
    assert_eq!(without_toughness.toughness_point, None);
    assert_eq!(without_toughness.is_broken, None);

    let with_toughness = Defender::test_monster(1_163_857_113, -2, 1, 2).unwrap();
    assert!(with_toughness.toughness_value.is_some());
    assert!(with_toughness.toughness_point.is_some());
    assert_eq!(with_toughness.is_broken, Some(false));
}

#[test]
fn monster_unique_skill_level_is_not_serialized_as_a_hero_ex_rank() {
    crate::test_support::init_config();

    let monster = Defender::test_monster(4_030_703, -3, 1, 2).unwrap();

    assert_eq!(monster.ex_skill, Some(40_231_331));
    assert_eq!(monster.ex_skill_level, Some(0));
}

#[test]
fn monster_moxie_maximum_uses_its_skill_template() {
    crate::test_support::init_config();

    let mut monster = Defender::test_monster(109_360_002, -1, 1, 2).unwrap();

    assert_eq!(monster.ex_point_max, Some(2));

    let without_moxie = Defender::test_monster(8_101, -2, 1, 2).unwrap();
    assert_eq!(without_moxie.ex_point_max, Some(0));

    monster.ex_point = Some(2);
    let mut manager = crate::engine::manager::ex_point::ExPointManager::default();
    manager.register(&monster);

    assert!(manager.is_full(-1));
}

#[test]
fn monster_starts_with_configured_moxie() {
    crate::test_support::init_config();

    let setup = Defender::get(1001, 2).unwrap();
    let monster = setup
        .team
        .entitys
        .iter()
        .find(|entity| entity.model_id == Some(100104))
        .unwrap();

    assert_eq!(monster.ex_point, Some(5));
}

#[test]
fn monster_preserves_all_configured_power_resources() {
    crate::test_support::init_config();

    let monster = Defender::test_monster(109_380_001, -1, 1, 2).unwrap();
    let powers = monster
        .power_infos
        .iter()
        .map(|power| (power.power_id, power.num, power.max))
        .collect::<Vec<_>>();

    assert_eq!(
        powers,
        vec![(Some(10), Some(0), Some(100)), (Some(9), Some(0), Some(4))]
    );
}

#[test]
fn tower_supporter_uses_reserved_normal_uid_space() {
    crate::test_support::init_config();

    let setup = Defender::get(9000303, 1).unwrap();

    assert_eq!(
        setup
            .team
            .entitys
            .iter()
            .filter_map(|entity| entity.uid)
            .collect::<Vec<_>>(),
        vec![-2, -3, -4]
    );
    assert_eq!(setup.attacker_sp_entitys[0].uid, Some(-6));
    assert_eq!(setup.attacker_sp_entitys[0].model_id, Some(900030304));
    assert_eq!(setup.attacker_sp_entitys[0].position, Some(5));
}

#[test]
fn attacker_sp_supporter_uses_player_max_for_slot_position() {
    crate::test_support::init_config();

    let setup = Defender::get(1811, 1).unwrap();

    assert_eq!(setup.attacker_sp_entitys[0].model_id, Some(181103));
    assert_eq!(setup.attacker_sp_entitys[0].team_type, Some(1));
    assert_eq!(setup.attacker_sp_entitys[0].position, Some(5));
}

#[test]
fn monster_weak_careers_fall_back_to_skill_template() {
    crate::test_support::init_config();

    let pneuma_phase_2 = Defender::test_monster(117_371_020, -1, 1, 2).unwrap();
    assert_eq!(pneuma_phase_2.weak_careers, vec![2, 4]);

    let morgan_phase_2 = Defender::test_monster(119_403_130, -2, 1, 2).unwrap();
    assert_eq!(morgan_phase_2.weak_careers, vec![2]);

    let monster_override = Defender::test_monster(109_350_221, -3, 1, 2).unwrap();
    assert_eq!(monster_override.weak_careers, vec![2, 4]);
}

#[test]
fn reserve_and_wave_uids_never_overlap_specials_or_summons() {
    use crate::engine::manager::wave::WaveManager;
    use sonettobuf::{Fight, FightTeam};
    use std::collections::HashSet;
    let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());
    for battle in [
        1305, 2305, 800705, 9110702, 501206, 501207, 501305, 501306, 616103, 9014006, 9014007,
        502307, 812909, 813009, 8231009, 8234009, 1208, 1401, 612129, 9110103, 9121002, 9130802,
        117351120, 117352120, 9000303, 2514,
    ] {
        let setup = Defender::get(battle, 1).unwrap();
        let fight = Fight {
            battle_id: Some(battle),
            cur_wave: Some(1),
            attacker: Some(FightTeam {
                sp_entitys: setup.attacker_sp_entitys,
                sp_fight_entities: setup.attacker_sp_fight_entities,
                ..Default::default()
            }),
            defender: Some(setup.team),
            ..Default::default()
        };
        let mut used = HashSet::from([-1]);
        for team in fight.attacker.iter().chain(&fight.defender) {
            for entity in team
                .entitys
                .iter()
                .chain(&team.sub_entitys)
                .chain(&team.sp_entitys)
                .chain(&team.sp_fight_entities)
            {
                assert!(
                    used.insert(entity.uid.unwrap()),
                    "duplicate opening UID in {battle}"
                );
            }
        }
        let mut waves = WaveManager::seed(&fight);
        let reserved = catalog.defender_reservation_count(&fight);
        while let Some(wave) = waves.advance(catalog).unwrap() {
            for entity in wave.entitys.iter().chain(&wave.sub_entitys) {
                let uid = entity.uid.unwrap();
                assert!(used.insert(uid), "duplicate wave UID {uid} in {battle}");
                assert!(
                    uid.unsigned_abs() <= reserved as u64,
                    "summon range in {battle}"
                );
            }
        }
    }
}
