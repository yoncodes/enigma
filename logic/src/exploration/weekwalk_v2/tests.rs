use super::*;

async fn test_db() -> SqlitePool {
    crate::init_test_server_config();
    config::init(&format!(
        "{}/../data/excel2json",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap();
    let db = sqlx::sqlite::SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    database::run_migrations(&db).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (1, 'weekwalk-v2', 0, 0)",
    )
    .execute(&db)
    .await
    .unwrap();
    db
}

#[tokio::test]
async fn info_seeds_captured_season_and_preserves_progress() {
    let db = test_db().await;
    let schedule = &common::config().weekwalk_v2.schedule[0];

    let reply = info_at(&db, 1, schedule.start_time).await.unwrap();
    let info = reply.info.unwrap();
    assert_eq!(info.time_id, Some(21));
    assert_eq!(info.start_time, Some(1_793_527_200_000));
    assert_eq!(info.end_time, Some(1_796_119_200_000));
    assert_eq!(info.pop_rule, Some(true));
    assert!(info.snapshot_infos.is_empty());
    assert_eq!(
        info.layer_infos
            .iter()
            .map(|layer| (layer.id, layer.scene_id, layer.unlock))
            .collect::<Vec<_>>(),
        [
            (Some(1069), Some(41), Some(true)),
            (Some(1070), Some(42), Some(false)),
            (Some(1071), Some(43), Some(false)),
            (Some(1072), Some(44), Some(false)),
        ]
    );
    let expected = [
        (120384100, 400001),
        (120384200, 400002),
        (120384300, 400006),
        (120384400, 400007),
        (120384500, 400011),
        (120384600, 400012),
        (120384700, 400016),
        (120384800, 400017),
    ];
    for (layer_index, layer) in info.layer_infos.iter().enumerate() {
        assert_eq!(layer.all_pass, Some(false));
        assert_eq!(layer.finished, Some(false));
        assert_eq!(layer.show_finished, Some(false));
        assert_eq!(layer.params, None);
        assert_eq!(layer.battle_infos.len(), 2);
        assert_eq!(layer.element_infos.len(), 2);
        for (battle_index, battle) in layer.battle_infos.iter().enumerate() {
            let (battle_id, element_id) = expected[layer_index * 2 + battle_index];
            assert_eq!(battle.battle_id, Some(battle_id));
            assert_eq!(battle.status, Some(0));
            assert!(battle.hero_ids.is_empty());
            assert!(battle.choose_skill_ids.is_empty());
            assert_eq!(battle.hero_group_select, Some(0));
            assert_eq!(battle.element_id, Some(element_id));
            assert!(battle.cup_infos.is_empty());
            assert_eq!(battle.params, None);
            assert_eq!(
                layer.element_infos[battle_index],
                sonettobuf::WeekwalkVer2ElementInfo {
                    element_id: Some(element_id),
                    finish: Some(false),
                    index: Some(battle_index as i32 + 1),
                    visible: Some(battle_index == 0),
                }
            );
        }
    }
    let previous = info.prev_settle.unwrap();
    assert_eq!(previous.max_layer_id, Some(0));
    assert_eq!(previous.max_battle_id, Some(0));
    assert_eq!(previous.max_battle_index, Some(0));
    assert_eq!(previous.show, Some(false));
    assert_eq!(
        previous
            .layer_infos
            .iter()
            .map(|layer| layer.layer_id)
            .collect::<Vec<_>>(),
        [Some(1077), Some(1078), Some(1079), Some(1080)]
    );

    sqlx::query(
        "UPDATE user_weekwalk_v2_layers SET show_finished = 1
         WHERE user_id = 1 AND layer_id = 1069",
    )
    .execute(&db)
    .await
    .unwrap();
    let reloaded = info_at(&db, 1, schedule.end_time - 1)
        .await
        .unwrap()
        .info
        .unwrap();
    assert_eq!(reloaded.layer_infos[0].show_finished, Some(true));

    let last_end = common::config()
        .weekwalk_v2
        .schedule
        .iter()
        .map(|schedule| schedule.end_time)
        .max()
        .unwrap();
    assert!(matches!(
        info_at(&db, 1, last_end + 1).await,
        Err(AppError::WeekwalkV2Inactive)
    ));
    assert_eq!(
        weekwalk_v2::get_weekwalk_v2_info(&db, 1).await.unwrap(),
        reloaded
    );
}

#[tokio::test]
async fn shared_season_boundary_seeds_the_new_layers_and_preserves_previous_results() {
    let db = test_db().await;
    let schedule = &common::config().weekwalk_v2.schedule;
    let boundary = schedule[0].end_time;
    assert_eq!(schedule[1].start_time, boundary);

    let old = info_at(&db, 1, boundary - 1).await.unwrap().info.unwrap();
    assert_eq!(old.time_id, Some(21));
    sqlx::query(
        "UPDATE user_weekwalk_v2_battles SET status = 1
         WHERE user_id = 1 AND battle_id IN (120384100, 120384200, 120384300)",
    )
    .execute(&db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO user_weekwalk_v2_cups (user_id, layer_id, battle_id, cup_id, result)
         VALUES (1, 1069, 120384100, 1, 4), (1, 1069, 120384100, 2, 4),
                (1, 1069, 120384200, 3, 3), (1, 1070, 120384300, 4, 4)",
    )
    .execute(&db)
    .await
    .unwrap();

    let new = info_at(&db, 1, boundary).await.unwrap().info.unwrap();
    assert_eq!(new.time_id, Some(22));
    assert_eq!(new.end_time, Some(1_798_797_600_000));
    assert_eq!(
        new.layer_infos
            .iter()
            .map(|layer| {
                let battles: Vec<_> = layer
                    .battle_infos
                    .iter()
                    .map(|battle| (battle.battle_id.unwrap(), battle.element_id.unwrap()))
                    .collect();
                assert!(
                    layer
                        .battle_infos
                        .iter()
                        .all(|battle| battle.status == Some(0))
                );
                (layer.id.unwrap(), battles)
            })
            .collect::<Vec<_>>(),
        [
            (1073, vec![(120393100, 400001), (120393200, 400002)]),
            (1074, vec![(120393300, 400006), (120393400, 400007)]),
            (1075, vec![(120393500, 400011), (120393600, 400012)]),
            (1076, vec![(120393700, 400016), (120393800, 400017)]),
        ]
    );
    let mut previous = new.prev_settle.unwrap();
    assert_eq!(
        (
            previous.max_layer_id,
            previous.max_battle_id,
            previous.max_battle_index
        ),
        (Some(1070), Some(120384300), Some(1))
    );
    assert_eq!(previous.show, Some(true));
    assert_eq!(
        previous
            .layer_infos
            .iter()
            .map(|layer| layer.platinum_cup_num)
            .collect::<Vec<_>>(),
        [Some(1), Some(1), Some(0), Some(0)]
    );

    weekwalk_v2::mark_previous_settlement_shown(&db, 1)
        .await
        .unwrap();
    previous.show = Some(false);
    let reloaded = info_at(&db, 1, boundary + 1).await.unwrap().info.unwrap();
    assert_eq!(reloaded.prev_settle, Some(previous));
}

#[tokio::test]
async fn mark_finished_shown_persists_the_captured_layer_flag() {
    let db = test_db().await;
    let schedule = &common::config().weekwalk_v2.schedule[0];

    assert!(
        mark_finished_shown_at(&db, 1, 1069, schedule.start_time)
            .await
            .is_err()
    );
    sqlx::query(
        "UPDATE user_weekwalk_v2_layers SET all_pass = 1, finished = 1
         WHERE user_id = 1 AND layer_id = 1069",
    )
    .execute(&db)
    .await
    .unwrap();
    let reply = mark_finished_shown_at(&db, 1, 1069, schedule.start_time)
        .await
        .unwrap();
    assert_eq!(reply.layer_id, Some(1069));
    let info = info_at(&db, 1, schedule.start_time)
        .await
        .unwrap()
        .info
        .unwrap();
    assert_eq!(info.layer_infos[0].show_finished, Some(true));

    assert!(
        mark_finished_shown_at(&db, 1, 9999, schedule.start_time)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn change_group_persists_an_owned_group_for_the_captured_battle() {
    let db = test_db().await;
    let schedule = &common::config().weekwalk_v2.schedule[0];
    sqlx::query(
        "INSERT INTO hero_groups_common
         (user_id, group_id, created_at, updated_at) VALUES (1, 3, 0, 0)",
    )
    .execute(&db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (2, 'other-weekwalk-player', 0, 0)",
    )
    .execute(&db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO hero_groups_common
         (user_id, group_id, created_at, updated_at) VALUES (2, 4, 0, 0)",
    )
    .execute(&db)
    .await
    .unwrap();

    let reply = change_group_at(&db, 1, 1069, 120384100, 3, schedule.start_time)
        .await
        .unwrap();
    assert_eq!(reply.layer_id, Some(1069));
    assert_eq!(reply.battle_id, Some(120384100));
    assert_eq!(reply.select, Some(3));
    let info = info_at(&db, 1, schedule.start_time)
        .await
        .unwrap()
        .info
        .unwrap();
    assert_eq!(
        info.layer_infos[0].battle_infos[0].hero_group_select,
        Some(3)
    );

    assert!(
        change_group_at(&db, 1, 1069, 120384100, 4, schedule.start_time)
            .await
            .is_err()
    );
    assert!(
        change_group_at(&db, 1, 1070, 120384300, 3, schedule.start_time)
            .await
            .is_err()
    );
    assert!(
        change_group_at(&db, 1, 1069, 120384200, 3, schedule.start_time)
            .await
            .is_err()
    );
    sqlx::query(
        "UPDATE user_weekwalk_v2_battles SET status = 1
         WHERE user_id = 1 AND layer_id = 1069 AND battle_id = 120384100",
    )
    .execute(&db)
    .await
    .unwrap();
    assert!(
        change_group_at(&db, 1, 1069, 120384100, 3, schedule.start_time)
            .await
            .is_err()
    );
    assert!(
        change_group_at(&db, 1, 1069, 9999, 3, schedule.start_time)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn choose_skill_persists_one_unlocked_skill_for_an_owned_group() {
    let db = test_db().await;
    let schedule = &common::config().weekwalk_v2.schedule[0];
    sqlx::query(
        "INSERT INTO hero_groups_common
         (user_id, group_id, created_at, updated_at) VALUES (1, 3, 0, 0)",
    )
    .execute(&db)
    .await
    .unwrap();

    let reply = choose_skill_at(&db, 1, 3, vec![2017], schedule.start_time)
        .await
        .unwrap();
    assert_eq!(reply.no, Some(3));
    assert_eq!(reply.skill_ids, [2017]);
    let info = info_at(&db, 1, schedule.start_time)
        .await
        .unwrap()
        .info
        .unwrap();
    assert_eq!(info.snapshot_infos[0].no, Some(3));
    assert_eq!(info.snapshot_infos[0].skill_ids, [2017]);

    assert!(
        choose_skill_at(&db, 1, 3, vec![2033], schedule.start_time)
            .await
            .is_err()
    );
    assert!(
        choose_skill_at(&db, 1, 3, vec![2017, 2019], schedule.start_time)
            .await
            .is_err()
    );
    assert!(
        choose_skill_at(&db, 1, 4, vec![2017], schedule.start_time)
            .await
            .is_err()
    );
    sqlx::query(
        "UPDATE user_weekwalk_v2_layers SET unlock = 1
         WHERE user_id = 1 AND layer_id = 1071",
    )
    .execute(&db)
    .await
    .unwrap();
    let later = choose_skill_at(&db, 1, 3, vec![2033], schedule.start_time)
        .await
        .unwrap();
    assert_eq!(later.skill_ids, [2033]);

    let cleared = choose_skill_at(&db, 1, 3, vec![], schedule.start_time)
        .await
        .unwrap();
    assert!(cleared.skill_ids.is_empty());
    let info = info_at(&db, 1, schedule.start_time)
        .await
        .unwrap()
        .info
        .unwrap();
    assert!(info.snapshot_infos[0].skill_ids.is_empty());
}

#[tokio::test]
async fn battle_completion_evaluates_cups_syncs_tasks_locks_heroes_and_resets() {
    let db = test_db().await;
    let schedule = &common::config().weekwalk_v2.schedule[0];
    let now = schedule.start_time;

    let front_ctx = prepare_battle_at(&db, 1, 1069, 400001, vec![2017], now)
        .await
        .unwrap();
    assert_eq!(front_ctx.battle_id, 120384100);
    assert_eq!(front_ctx.fight_type, 1);
    assert!(!front_ctx.default_rules.is_empty());
    assert!(!front_ctx.choose_skill_rules.is_empty());

    // Rear battle is locked before front finishes
    assert!(
        prepare_battle_at(&db, 1, 1069, 400002, vec![], now)
            .await
            .is_err()
    );

    let fight_id = database::db::game::battle::create_fight_instance(
        &db,
        database::db::game::battle::NewFightInstance {
            user_id: 1,
            episode_id: 2600101,
            battle_id: front_ctx.battle_id,
            multiplication: 1,
            entry_cost: "{}",
            checkpoint: "{}",
            created_at: 0,
        },
    )
    .await
    .unwrap();
    let stats = vec![
        WeekwalkV2HeroBattleStat {
            hero_id: 3114,
            harm: 500_000,
            single_high_harm: 500_000,
            hurt: 1_000,
            heal: 0,
            healed: 0,
        },
        WeekwalkV2HeroBattleStat {
            hero_id: 3125,
            harm: 10_000,
            single_high_harm: 10_000,
            hurt: 5_000,
            heal: 80_000,
            healed: 0,
        },
    ];
    let settlement = complete_battle_at(
        &db,
        1,
        &front_ctx,
        fight_id,
        &[3114, 3125],
        &[381101, 381102, 381103, 381104, 381105, 381106, 381107],
        &stats,
        now,
    )
    .await
    .unwrap();
    assert_eq!(settlement.fight_settle.result, Some(1));
    assert_eq!(
        settlement
            .fight_settle
            .cup_infos
            .iter()
            .map(|cup| (cup.id.unwrap(), cup.result.unwrap()))
            .collect::<Vec<_>>(),
        vec![(381100, 3), (381101, 3), (381107, 4)]
    );
    assert!(settlement.settle_info_update.is_none());

    // Layer 1 cup tasks should advance to progress=2 (2 standard gold cups; platinum excluded from 1..=3)
    let task_2610004 = settlement
        .task_updates
        .iter()
        .find(|task| task.task_id == 2610004)
        .unwrap();
    assert_eq!(task_2610004.progress, 2);
    assert!(task_2610004.has_finished);
    let task_2610007 = settlement
        .task_updates
        .iter()
        .find(|task| task.task_id == 2610007)
        .unwrap();
    assert_eq!(task_2610007.progress, 2);
    assert!(task_2610007.has_finished);
    let task_2610008 = settlement
        .task_updates
        .iter()
        .find(|task| task.task_id == 2610008)
        .unwrap();
    assert_eq!(task_2610008.progress, 2);
    assert!(!task_2610008.has_finished);

    // Rear battle is now unlocked, but reusing front hero 3114 is rejected
    let rear_ctx = prepare_battle_at(&db, 1, 1069, 400002, vec![], now)
        .await
        .unwrap();
    assert_eq!(rear_ctx.battle_id, 120384200);
    assert_eq!(rear_ctx.fight_type, 2);
    assert!(
        validate_battle_heroes(&db, 1, 1069, rear_ctx.battle_id, &[3114])
            .await
            .is_err()
    );
    validate_battle_heroes(&db, 1, 1069, rear_ctx.battle_id, &[3120])
        .await
        .unwrap();

    // Complete rear battle -> layer 1069 all_pass & layer 1070 unlocked
    let rear_fight_id = database::db::game::battle::create_fight_instance(
        &db,
        database::db::game::battle::NewFightInstance {
            user_id: 1,
            episode_id: 2600101,
            battle_id: rear_ctx.battle_id,
            multiplication: 1,
            entry_cost: "{}",
            checkpoint: "{}",
            created_at: 0,
        },
    )
    .await
    .unwrap();
    let rear_settlement = complete_battle_at(
        &db,
        1,
        &rear_ctx,
        rear_fight_id,
        &[3120],
        &[381201, 381202, 381203, 381204, 381205, 381206, 381207],
        &[WeekwalkV2HeroBattleStat {
            hero_id: 3120,
            harm: 100_000,
            single_high_harm: 100_000,
            hurt: 40_000,
            heal: 5_000,
            healed: 0,
        }],
        now,
    )
    .await
    .unwrap();
    let updated_info = rear_settlement.info_update.info.unwrap();
    assert_eq!(updated_info.layer_infos[0].all_pass, Some(true));
    assert_eq!(updated_info.layer_infos[0].finished, Some(true));
    assert_eq!(updated_info.layer_infos[1].unlock, Some(true));

    // Settle info MVP calculation picks top harm (3114), heal (3125), hurt (3120)
    let settle = settle_info_at(&db, 1, now)
        .await
        .unwrap()
        .settle_info
        .unwrap();
    assert_eq!(settle.harm_hero.unwrap().hero_id, Some(3114));
    assert_eq!(settle.heal_hero.unwrap().hero_id, Some(3125));
    assert_eq!(settle.hurt_hero.unwrap().hero_id, Some(3120));

    // Reset front battle unlocks its heroes while keeping rear finished & historical cups
    let reset_reply = reset_layer_at(&db, 1, 1069, Some(120384100), now)
        .await
        .unwrap();
    let reset_layer = reset_reply.layer_info.unwrap();
    assert_eq!(reset_layer.all_pass, Some(false));
    assert_eq!(reset_layer.battle_infos[0].status, Some(0));
    assert!(reset_layer.battle_infos[0].hero_ids.is_empty());
    assert_eq!(reset_layer.battle_infos[1].status, Some(1));
    validate_battle_heroes(&db, 1, 1069, 120384200, &[3114])
        .await
        .unwrap();

    // Mark pop rule clears pop_rule flag
    mark_pop_rule(&db, 1).await.unwrap();
    let reloaded = info_at(&db, 1, now).await.unwrap().info.unwrap();
    assert_eq!(reloaded.pop_rule, Some(false));
}
