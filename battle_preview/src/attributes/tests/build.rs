use super::*;

#[test]
fn missing_build_metadata_fails_loudly() {
    crate::init_test_config();
    let directory = test_directory("missing-build");
    let error = preview_attributes(
        &fight(42),
        &directory.join("BeginRoundReply_1.json"),
        StartRequestSource::Discover,
    )
    .unwrap_err()
    .to_string();

    assert!(error.contains("missing build metadata"));
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn missing_talent_does_not_guess_a_default() {
    crate::init_test_config();
    let mut hero = hero(42);
    hero.talent = None;

    assert!(
        preview_build_input(&fight(42).attacker.unwrap().entitys[0], &hero, None)
            .unwrap_err()
            .to_string()
            .contains("missing talent")
    );
}

#[test]
fn missing_rank_does_not_infer_from_level() {
    crate::init_test_config();
    let mut hero = hero(42);
    hero.rank = None;

    assert!(
        preview_build_input(&fight(42).attacker.unwrap().entitys[0], &hero, None)
            .unwrap_err()
            .to_string()
            .contains("missing rank")
    );
}

#[test]
fn invalid_positive_trial_id_fails_loudly() {
    crate::init_test_config();
    let directory = test_directory("invalid-trial");
    let mut fight = fight(42);
    fight.attacker.as_mut().unwrap().entitys[0].trial_id = Some(i32::MAX);

    assert!(
        preview_attributes(
            &fight,
            &directory.join("BeginRoundReply_1.json"),
            StartRequestSource::Discover
        )
        .unwrap_err()
        .to_string()
        .contains("invalid trial")
    );
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn battle_balance_applies_to_the_full_equipment_loadout() {
    crate::init_test_config();
    let uid = 42;
    let directory = test_directory("balanced-loadout");
    let hero = hero(uid);
    write_roster(&directory, hero.clone());
    write_request(&directory, Vec::new(), true);
    let mut fight = fight(uid);
    fight.battle_id = Some(116385108);
    for equip in &mut fight.attacker.as_mut().unwrap().entitys[0].equips {
        equip.equip_lv = Some(50);
    }
    let entity = &fight.attacker.as_ref().unwrap().entitys[0];
    let build = preview_build_input(entity, &hero, None).unwrap();
    let equips = validated_equipment_loadout(entity, &hero, None, None).unwrap();
    let balance = request_battle_balance(&fight, true).unwrap().unwrap();
    let expected = balance.stats_for(&build, &equips);
    let unbalanced = Stats::build_for_loadout(&build, &equips);

    assert_eq!(
        preview_attributes(
            &fight,
            &directory.join("BeginRoundReply_1.json"),
            StartRequestSource::Discover
        )
        .unwrap(),
        (vec![(uid, expected.ex())], vec![(uid, expected.sp())]),
    );
    assert_ne!(expected, unbalanced);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn loadout_diffs_report_fields_that_differ_from_the_rebuilt_entity() {
    crate::init_test_config();
    let uid = 42;
    let directory = test_directory("loadout");
    let hero = hero(uid);
    write_roster(&directory, hero.clone());
    let mut fight = fight(uid);
    let entity = &mut fight.attacker.as_mut().unwrap().entitys[0];
    let built = EntityBuilder::new(preview_build_input(entity, &hero, None).unwrap(), 0, 0)
        .build()
        .unwrap();
    entity.skill_group1 = built.skill_group1.clone();
    entity.skill_group2 = built.skill_group2.clone();
    entity.ex_skill = built.ex_skill;
    entity.ex_point_type = built.ex_point_type;
    entity.passive_skill = built.passive_skill.iter().rev().copied().collect();
    let path = directory.join("StartDungeonReply.json");

    let diffs = loadout_diffs(&fight, &path).unwrap();
    assert!(diffs.fields.is_empty() && diffs.extra_passives.is_empty());
    assert!(diffs.live_only_passives.is_empty());

    let entity = &mut fight.attacker.as_mut().unwrap().entitys[0];
    entity.ex_skill = Some(1);
    entity.passive_skill.push(1);
    let diffs = loadout_diffs(&fight, &path).unwrap();
    assert_eq!(diffs.fields.len(), 1);
    assert!(diffs.fields[0].contains("exSkill"));
    assert!(diffs.extra_passives.is_empty());
    assert_eq!(diffs.live_only_passives.len(), 1);

    let entity = &mut fight.attacker.as_mut().unwrap().entitys[0];
    let removed = entity.passive_skill.remove(0);
    let diffs = loadout_diffs(&fight, &path).unwrap();
    assert_eq!(diffs.extra_passives.len(), 1);
    assert!(diffs.extra_passives[0].contains(&removed.to_string()));
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn configured_trial_uses_configured_attributes_without_roster_metadata() {
    crate::init_test_config();
    let uid = 42;
    let trial_id = 116385001;
    let mut fight = fight(uid);
    let entity = &mut fight.attacker.as_mut().unwrap().entitys[0];
    entity.trial_id = Some(trial_id);
    entity.equips.clear();
    entity.equip_uid = None;
    let directory = test_directory("trial");
    let (_, expected) = EntityBuilder::trial(trial_id, uid, 0, 0).unwrap();

    assert_eq!(
        preview_attributes(
            &fight,
            &directory.join("BeginRoundReply_1.json"),
            StartRequestSource::Discover
        )
        .unwrap(),
        (vec![(uid, expected.ex())], vec![(uid, expected.sp())]),
    );
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn configured_story_aid_uses_runtime_monster_attributes() {
    crate::init_test_config();
    let directory = test_directory("story-aid");
    let path = directory.join("StartDungeonReply.json");
    let mut fight = fight(-1);
    fight.battle_id = Some(11021);
    fight.attacker.as_mut().unwrap().entitys[0] = FightEntityInfo {
        uid: Some(-1),
        model_id: Some(110205),
        entity_type: Some(2),
        position: Some(1),
        team_type: Some(1),
        level: Some(1),
        ..Default::default()
    };

    let (ex, sp) = preview_attributes(&fight, &path, StartRequestSource::Discover).unwrap();
    assert!(ex.is_empty() && sp.is_empty());
    assert!(loadout_diffs(&fight, &path).is_ok());

    let entity = &mut fight.attacker.as_mut().unwrap().entitys[0];
    entity.model_id = Some(110204);
    assert!(
        preview_attributes(&fight, &path, StartRequestSource::Discover)
            .unwrap_err()
            .to_string()
            .contains("mismatch")
    );
    assert!(loadout_diffs(&fight, &path).is_err());

    let entity = &mut fight.attacker.as_mut().unwrap().entitys[0];
    entity.model_id = Some(110205);
    entity.uid = Some(-3);
    assert!(
        loadout_diffs(&fight, &path)
            .unwrap_err()
            .to_string()
            .contains("uid -3 is not declared by the battle")
    );

    fight.battle_id = Some(116320061);
    fight.attacker.as_mut().unwrap().entitys[0].uid = Some(-1);
    assert!(
        preview_attributes(&fight, &path, StartRequestSource::Discover)
            .unwrap_err()
            .to_string()
            .contains("uid -1 is not declared by the battle")
    );
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn sorted_updates_override_roster_build_metadata() {
    crate::init_test_config();
    let uid = 42;
    let directory = test_directory("precedence");
    write_roster(&directory, hero(uid));
    let mut earlier = hero(uid);
    earlier.talent = Some(8);
    let mut later = hero(uid);
    later.talent = Some(12);
    fs::write(
        directory.join("HeroUpdatePush_2.json"),
        serde_json::to_vec(&HeroUpdatePush {
            hero_updates: vec![later.clone()],
            hide_hero_uids: Vec::new(),
        })
        .unwrap(),
    )
    .unwrap();
    fs::write(
        directory.join("HeroUpdatePush_1.json"),
        serde_json::to_vec(&HeroUpdatePush {
            hero_updates: vec![earlier],
            hide_hero_uids: Vec::new(),
        })
        .unwrap(),
    )
    .unwrap();

    let heroes = battle_build_metadata(&directory.join("BeginRoundReply_1.json")).unwrap();

    assert_eq!(heroes[&uid].talent, later.talent);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn assist_talent_style_reconciles_to_unstyled_only_when_captured_attr_matches() {
    crate::init_test_config();
    let mut build = battle::tooling::entity::HeroBuildInput {
        uid: 261_557_688,
        user_id: 412_887_832,
        hero_id: 3139,
        skin: 313_902,
        level: 180,
        rank: 4,
        ex_skill_level: 2,
        talent: 13,
        talent_style: 2,
        talent_placements: vec![62, 15, 15, 11, 16, 16, 14, 14, 11, 19, 17, 17, 17, 18],
        destiny_rank: 0,
        destiny_stone: 0,
        extra_str: String::new(),
    };
    let equips = [battle::tooling::entity::EquipmentBuildInput {
        uid: 91_412_102,
        equip_id: 1501,
        level: 60,
        break_level: 3,
        refine_level: 1,
    }];
    let styled_stats = Stats::build_for_captured_loadout(&build, &equips);
    let mut unstyled_build = build.clone();
    unstyled_build.talent_style = 0;
    let unstyled_stats = Stats::build_for_captured_loadout(&unstyled_build, &equips);
    assert_ne!(styled_stats.hp, unstyled_stats.hp);
    assert_ne!(
        styled_stats.normal_skill_rate,
        unstyled_stats.normal_skill_rate
    );

    let unstyled_entity = FightEntityInfo {
        uid: Some(build.uid),
        model_id: Some(build.hero_id),
        attr: Some(unstyled_stats.base()),
        ..Default::default()
    };
    let mut assist_build = build.clone();
    let reconciled =
        build_reconciled_stats(&unstyled_entity, true, &mut assist_build, &equips, None);
    assert_eq!(assist_build.talent_style, 0);
    assert_eq!(reconciled, unstyled_stats);

    // Non-assist heroes never silently drop their configured talent_style.
    let mut owned_build = build.clone();
    let kept_owned =
        build_reconciled_stats(&unstyled_entity, false, &mut owned_build, &equips, None);
    assert_eq!(owned_build.talent_style, 2);
    assert_eq!(kept_owned, styled_stats);

    // Assist heroes whose styled stats already match entity.attr preserve talent_style.
    let styled_entity = FightEntityInfo {
        uid: Some(build.uid),
        model_id: Some(build.hero_id),
        attr: Some(styled_stats.base()),
        ..Default::default()
    };
    let kept_assist = build_reconciled_stats(&styled_entity, true, &mut build, &equips, None);
    assert_eq!(build.talent_style, 2);
    assert_eq!(kept_assist, styled_stats);
}
