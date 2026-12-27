use super::*;
use sqlx::sqlite::SqlitePoolOptions;

async fn pool() -> SqlitePool {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    crate::run_migrations(&pool).await.unwrap();
    for (user_id, username) in [(1, "first"), (2, "other"), (3, "missing")] {
        sqlx::query("INSERT INTO users (id, username, created_at, updated_at) VALUES (?, ?, 0, 0)")
            .bind(user_id)
            .bind(username)
            .execute(&pool)
            .await
            .unwrap();
    }
    pool
}

fn map(map_id: i32, layer: i32) -> WeekwalkMapSeed {
    WeekwalkMapSeed {
        map_id,
        scene_id: map_id,
        layer,
        is_deep: layer >= 11,
        buff_id: 0,
        encounters: vec![
            WeekwalkEncounterSeed {
                battle_id: map_id * 10 + 1,
                element_id: map_id * 10 + 2,
                visible: true,
            },
            WeekwalkEncounterSeed {
                battle_id: map_id * 10 + 3,
                element_id: map_id * 10 + 4,
                visible: false,
            },
        ],
    }
}

fn front(map: &WeekwalkMapSeed) -> WeekwalkEncounterSeed {
    map.encounters[0]
}

fn rear(map: &WeekwalkMapSeed) -> WeekwalkEncounterSeed {
    map.encounters[1]
}

fn finished(next_map: Option<WeekwalkMapSeed>) -> WeekwalkElementState {
    WeekwalkElementState {
        current_index: 0,
        next_index: 1,
        is_finish: true,
        next_map,
    }
}

async fn fight(pool: &SqlitePool, battle_id: i32) -> i64 {
    crate::db::game::battle::create_fight_instance(
        pool,
        crate::db::game::battle::NewFightInstance {
            user_id: 1,
            episode_id: 1,
            battle_id,
            multiplication: 1,
            entry_cost: "",
            checkpoint: "{}",
            created_at: 0,
        },
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn cycle_selects_front_then_rear_and_persists_next_map() {
    let pool = pool().await;
    let first = map(10, 11);
    let next = map(20, 12);
    ensure_cycle(&pool, 1, 7, 100, 200, &first).await.unwrap();

    let front_seed = front(&first);
    let rear_seed = rear(&first);
    let front_selection = select_battle(&pool, 1, first.map_id, front_seed.element_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(front_selection.battle_id, front_seed.battle_id);
    assert!(
        select_battle(&pool, 1, first.map_id, rear_seed.element_id)
            .await
            .unwrap()
            .is_none()
    );

    assert!(
        complete_battle(
            &pool,
            1,
            front_selection,
            WeekwalkBattleCompletion {
                star: 3,
                fight_id: fight(&pool, front_selection.battle_id).await,
                reveal_element_id: Some(rear_seed.element_id),
                state: finished(Some(next.clone())),
                heroes: WeekwalkBattleHeroes::default(),
            },
        )
        .await
        .unwrap()
        .is_some()
    );
    let rear = select_battle(&pool, 1, first.map_id, rear_seed.element_id)
        .await
        .unwrap()
        .unwrap();
    assert!(
        complete_battle(
            &pool,
            1,
            front_selection,
            WeekwalkBattleCompletion {
                star: 3,
                fight_id: 0,
                reveal_element_id: None,
                state: finished(Some(next.clone())),
                heroes: WeekwalkBattleHeroes::default(),
            },
        )
        .await
        .unwrap()
        .is_none()
    );
    assert!(
        complete_battle(
            &pool,
            1,
            rear,
            WeekwalkBattleCompletion {
                star: 2,
                fight_id: fight(&pool, rear.battle_id).await,
                reveal_element_id: None,
                state: finished(Some(next.clone())),
                heroes: WeekwalkBattleHeroes::default(),
            },
        )
        .await
        .unwrap()
        .is_some()
    );

    let (info, maps) = get_weekwalk_info(&pool, 1).await.unwrap();
    assert_eq!(info.max_layer, next.layer);
    assert_eq!(maps.len(), 2);
    assert_eq!(maps[0].is_finished, Some(1));
    assert_eq!(maps[1].id, Some(next.map_id));
    assert!(
        select_battle(&pool, 1, next.map_id, front(&next).element_id)
            .await
            .unwrap()
            .is_some()
    );
    assert!(get_weekwalk_info(&pool, 2).await.unwrap().1.is_empty());
}

#[tokio::test]
async fn hidden_rear_cannot_skip_the_front_encounter() {
    let pool = pool().await;
    let first = map(10, 11);
    let next = map(20, 12);
    ensure_cycle(&pool, 1, 7, 100, 200, &first).await.unwrap();

    let forged_rear = WeekwalkBattleSelection {
        map_id: first.map_id,
        element_id: rear(&first).element_id,
        battle_id: rear(&first).battle_id,
    };
    assert!(
        complete_battle(
            &pool,
            1,
            forged_rear,
            WeekwalkBattleCompletion {
                star: 3,
                fight_id: 0,
                reveal_element_id: None,
                state: finished(Some(next)),
                heroes: WeekwalkBattleHeroes::default(),
            },
        )
        .await
        .unwrap()
        .is_none()
    );
    let (_, maps) = get_weekwalk_info(&pool, 1).await.unwrap();
    assert_eq!(maps.len(), 1);
    assert_eq!(maps[0].is_finished, Some(0));
}

#[tokio::test]
async fn shallow_map_unlocks_next_after_all_encounters_finish() {
    let pool = pool().await;
    let first = WeekwalkMapSeed {
        map_id: 101,
        scene_id: 101,
        layer: 1,
        is_deep: false,
        buff_id: 0,
        encounters: (1..=5)
            .map(|index| WeekwalkEncounterSeed {
                battle_id: 800_100 + index,
                element_id: 10_110 + index,
                visible: true,
            })
            .collect(),
    };
    let next = WeekwalkMapSeed {
        map_id: 102,
        scene_id: 102,
        layer: 2,
        ..first.clone()
    };
    ensure_cycle(&pool, 1, 7, 100, 200, &first).await.unwrap();

    for (index, encounter) in first.encounters.iter().enumerate() {
        let selection = select_battle(&pool, 1, first.map_id, encounter.element_id)
            .await
            .unwrap()
            .unwrap();
        assert!(
            complete_battle(
                &pool,
                1,
                selection,
                WeekwalkBattleCompletion {
                    star: 2,
                    fight_id: fight(&pool, selection.battle_id).await,
                    reveal_element_id: None,
                    state: finished(Some(next.clone())),
                    heroes: WeekwalkBattleHeroes::default(),
                },
            )
            .await
            .unwrap()
            .is_some()
        );
        let (info, maps) = get_weekwalk_info(&pool, 1).await.unwrap();
        assert_eq!(maps.len(), if index == 4 { 2 } else { 1 });
        assert_eq!(info.max_layer, if index == 4 { 2 } else { 1 });
    }
}

#[tokio::test]
async fn current_deep_only_state_gains_the_first_shallow_map() {
    let pool = pool().await;
    let deep = map(900, 11);
    ensure_cycle(&pool, 1, 7, 100, 200, &deep).await.unwrap();
    let shallow = WeekwalkMapSeed {
        layer: 1,
        ..map(101, 1)
    };

    ensure_cycle(&pool, 1, 7, 150, 250, &shallow).await.unwrap();

    let (_, maps) = get_weekwalk_info(&pool, 1).await.unwrap();
    assert!(maps.iter().any(|map| map.id == Some(deep.map_id)));
    assert!(maps.iter().any(|map| map.id == Some(shallow.map_id)));

    let first = select_battle(&pool, 1, shallow.map_id, front(&shallow).element_id)
        .await
        .unwrap()
        .unwrap();
    assert!(
        complete_battle(
            &pool,
            1,
            first,
            WeekwalkBattleCompletion {
                star: 2,
                fight_id: fight(&pool, first.battle_id).await,
                reveal_element_id: Some(rear(&shallow).element_id),
                state: finished(Some(deep.clone())),
                heroes: WeekwalkBattleHeroes::default(),
            },
        )
        .await
        .unwrap()
        .is_some()
    );
    let second = select_battle(&pool, 1, shallow.map_id, rear(&shallow).element_id)
        .await
        .unwrap()
        .unwrap();
    assert!(
        complete_battle(
            &pool,
            1,
            second,
            WeekwalkBattleCompletion {
                star: 2,
                fight_id: fight(&pool, second.battle_id).await,
                reveal_element_id: None,
                state: finished(Some(deep.clone())),
                heroes: WeekwalkBattleHeroes::default(),
            },
        )
        .await
        .unwrap()
        .is_some()
    );
    let (info, maps) = get_weekwalk_info(&pool, 1).await.unwrap();
    assert_eq!(info.max_layer, 11);
    assert_eq!(maps.len(), 2);
}

#[tokio::test]
async fn dialog_history_replaces_only_the_selected_players_element() {
    let pool = pool().await;
    let map = map(101, 1);
    ensure_cycle(&pool, 1, 7, 100, 200, &map).await.unwrap();
    ensure_cycle(&pool, 2, 7, 100, 200, &map).await.unwrap();
    let element_id = front(&map).element_id;

    assert!(
        replace_element_history(&pool, 1, map.map_id, element_id, &["first".into()])
            .await
            .unwrap()
    );
    assert!(
        replace_element_history(&pool, 1, map.map_id, element_id, &["replacement".into()])
            .await
            .unwrap()
    );
    assert!(
        replace_element_history(&pool, 2, map.map_id, element_id, &["other".into()])
            .await
            .unwrap()
    );

    let (_, first) = get_weekwalk_info(&pool, 1).await.unwrap();
    let (_, other) = get_weekwalk_info(&pool, 2).await.unwrap();
    assert_eq!(first[0].element_infos[0].historylist, ["replacement"]);
    assert_eq!(other[0].element_infos[0].historylist, ["other"]);
    assert!(first[0].element_infos[1].historylist.is_empty());
}

#[tokio::test]
async fn overlapping_cycle_initialization_keeps_one_current_map() {
    let pool = SqlitePoolOptions::new()
        .max_connections(2)
        .connect("sqlite::memory:?cache=shared")
        .await
        .unwrap();
    crate::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at) VALUES (1, 'race', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    let first = map(10, 11);
    let (left, right) = tokio::join!(
        ensure_cycle(&pool, 1, 7, 100, 200, &first),
        ensure_cycle(&pool, 1, 7, 100, 200, &first),
    );
    left.unwrap();
    right.unwrap();
    let map_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM user_weekwalk_maps WHERE user_id = 1")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(map_count, 1);
}

#[tokio::test]
async fn expired_cycle_is_replaced_but_current_progress_is_kept() {
    let pool = pool().await;
    let first = map(10, 11);
    ensure_cycle(&pool, 2, 7, 100, 200, &map(40, 11))
        .await
        .unwrap();
    ensure_cycle(&pool, 1, 7, 100, 200, &first).await.unwrap();
    let selection = select_battle(&pool, 1, first.map_id, front(&first).element_id)
        .await
        .unwrap()
        .unwrap();
    assert!(
        complete_battle(
            &pool,
            1,
            selection,
            WeekwalkBattleCompletion {
                star: 3,
                fight_id: fight(&pool, selection.battle_id).await,
                reveal_element_id: Some(rear(&first).element_id),
                state: finished(None),
                heroes: WeekwalkBattleHeroes::default(),
            },
        )
        .await
        .unwrap()
        .is_some()
    );

    ensure_cycle(&pool, 1, 7, 150, 250, &first).await.unwrap();
    assert!(
        select_battle(&pool, 1, first.map_id, front(&first).element_id)
            .await
            .unwrap()
            .is_none()
    );
    ensure_cycle(&pool, 1, 8, 250, 350, &map(30, 11))
        .await
        .unwrap();
    let (info, maps) = get_weekwalk_info(&pool, 1).await.unwrap();
    assert_eq!(info.issue_id, 8);
    assert_eq!(maps.len(), 1);
    assert_eq!(maps[0].id, Some(30));
    assert_eq!(get_weekwalk_info(&pool, 2).await.unwrap().1.len(), 1);
}

#[tokio::test]
async fn shallow_settlement_ack_is_idempotent_and_player_scoped() {
    let pool = pool().await;
    for user_id in [1, 2] {
        sqlx::query(
            "INSERT INTO user_weekwalk_info (user_id, is_pop_shallow_settle) VALUES (?, TRUE)",
        )
        .bind(user_id)
        .execute(&pool)
        .await
        .unwrap();
    }

    mark_pop_shallow_settle(&pool, 1).await.unwrap();
    mark_pop_shallow_settle(&pool, 1).await.unwrap();
    mark_pop_shallow_settle(&pool, 3).await.unwrap();

    assert!(
        !get_weekwalk_info(&pool, 1)
            .await
            .unwrap()
            .0
            .is_pop_shallow_settle
    );
    assert!(
        get_weekwalk_info(&pool, 2)
            .await
            .unwrap()
            .0
            .is_pop_shallow_settle
    );
    assert!(
        !get_weekwalk_info(&pool, 3)
            .await
            .unwrap()
            .0
            .is_pop_shallow_settle
    );
    let missing_rows: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM user_weekwalk_info WHERE user_id = 3")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(missing_rows, 0);
}

#[tokio::test]
async fn deep_battle_records_hero_cd_and_partial_and_full_reset_restore_progress() {
    let pool = pool().await;
    let deep = map(9554, 11);
    let next = map(9555, 12);
    ensure_cycle(&pool, 1, 62, 100, 200, &deep).await.unwrap();

    let front_sel = select_battle(&pool, 1, deep.map_id, front(&deep).element_id)
        .await
        .unwrap()
        .unwrap();
    assert!(
        complete_battle(
            &pool,
            1,
            front_sel,
            WeekwalkBattleCompletion {
                star: 3,
                fight_id: fight(&pool, front_sel.battle_id).await,
                reveal_element_id: Some(rear(&deep).element_id),
                state: finished(Some(next.clone())),
                heroes: WeekwalkBattleHeroes {
                    hero_ids: &[3123, 3124, 3105, 3109],
                    record_cd: true,
                    show_select_cd: false,
                },
            },
        )
        .await
        .unwrap()
        .is_some()
    );
    assert_eq!(
        hero_ids_in_cd(&pool, 1, deep.map_id).await.unwrap(),
        vec![3105, 3109, 3123, 3124]
    );

    let rear_sel = select_battle(&pool, 1, deep.map_id, rear(&deep).element_id)
        .await
        .unwrap()
        .unwrap();
    assert!(
        complete_battle(
            &pool,
            1,
            rear_sel,
            WeekwalkBattleCompletion {
                star: 2,
                fight_id: fight(&pool, rear_sel.battle_id).await,
                reveal_element_id: None,
                state: finished(Some(next.clone())),
                heroes: WeekwalkBattleHeroes {
                    hero_ids: &[3001, 3002],
                    record_cd: true,
                    show_select_cd: false,
                },
            },
        )
        .await
        .unwrap()
        .is_some()
    );

    // Partial reset keeping front battle resets only rear battle and its heroes, while preserving max_star
    assert!(
        reset_layer(
            &pool,
            1,
            deep.map_id,
            Some(front_sel.battle_id),
            &deep.encounters,
            true,
        )
        .await
        .unwrap()
    );
    let (_, maps) = get_weekwalk_info(&pool, 1).await.unwrap();
    let updated = &maps[0];
    assert_eq!(updated.is_finish, Some(0));
    assert_eq!(updated.is_finished, Some(1));
    assert_eq!(updated.battle_infos[0].star, Some(3));
    assert_eq!(updated.battle_infos[0].max_star, Some(3));
    assert_eq!(updated.battle_infos[1].star, Some(0));
    assert_eq!(updated.battle_infos[1].max_star, Some(2));
    assert_eq!(
        hero_ids_in_cd(&pool, 1, deep.map_id).await.unwrap(),
        vec![3105, 3109, 3123, 3124]
    );
    assert!(
        select_battle(&pool, 1, deep.map_id, rear(&deep).element_id)
            .await
            .unwrap()
            .is_some()
    );

    // Full reset clears all stars, battle heroes, and hero CDs
    assert!(
        reset_layer(&pool, 1, deep.map_id, Some(0), &deep.encounters, true)
            .await
            .unwrap()
    );
    let (_, maps) = get_weekwalk_info(&pool, 1).await.unwrap();
    let updated = &maps[0];
    assert_eq!(updated.battle_infos[0].star, Some(0));
    assert_eq!(updated.battle_infos[0].max_star, Some(3));
    assert!(updated.battle_infos[0].hero_ids.is_empty());
    assert!(updated.hero_infos.is_empty());
    assert!(
        select_battle(&pool, 1, deep.map_id, front(&deep).element_id)
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        select_battle(&pool, 1, deep.map_id, rear(&deep).element_id)
            .await
            .unwrap()
            .is_none()
    );
}

#[tokio::test]
async fn select_not_cd_hero_clears_selected_heroes_and_flag() {
    let pool = pool().await;
    let shallow_hard = map(201, 6);
    ensure_cycle(&pool, 1, 62, 100, 200, &shallow_hard)
        .await
        .unwrap();
    let front_sel = select_battle(
        &pool,
        1,
        shallow_hard.map_id,
        front(&shallow_hard).element_id,
    )
    .await
    .unwrap()
    .unwrap();
    complete_battle(
        &pool,
        1,
        front_sel,
        WeekwalkBattleCompletion {
            star: 3,
            fight_id: fight(&pool, front_sel.battle_id).await,
            reveal_element_id: Some(rear(&shallow_hard).element_id),
            state: finished(None),
            heroes: WeekwalkBattleHeroes {
                hero_ids: &[3001, 3002, 3003],
                record_cd: true,
                show_select_cd: true,
            },
        },
    )
    .await
    .unwrap()
    .unwrap();

    let (_, maps) = get_weekwalk_info(&pool, 1).await.unwrap();
    assert_eq!(maps[0].is_show_select_cd, Some(true));
    assert!(
        clear_hero_cd(&pool, 1, shallow_hard.map_id, &[3001, 3003])
            .await
            .unwrap()
    );
    let (_, maps) = get_weekwalk_info(&pool, 1).await.unwrap();
    assert_eq!(maps[0].is_show_select_cd, Some(false));
    assert_eq!(
        hero_ids_in_cd(&pool, 1, shallow_hard.map_id).await.unwrap(),
        vec![3002]
    );
}
