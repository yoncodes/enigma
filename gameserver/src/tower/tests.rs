use super::*;
use crate::player::battle::ActiveBattle;
use database::db::game::tower as tower_db;
use sqlx::sqlite::SqlitePoolOptions;

#[test]
fn mop_up_uses_the_highest_unlocked_reward_tier() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    assert_eq!(
        battle::mop_up_reward(config::configs::get(), 49),
        Some("1#620102#5|1#620101#75")
    );
}

#[tokio::test]
async fn custom_talent_plan_uses_config_costs_and_persists_the_selection() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let tables = config::configs::get();
    let root = tables
        .tower_assist_talent
        .iter()
        .find(|row| row.start_node == 1)
        .unwrap();
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at) VALUES (16, 'talent', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    database::db::starter_data::load_all_starter_data(&pool, 16)
        .await
        .unwrap();

    change_talent_plan(&pool, 16, root.boss_id, 1)
        .await
        .unwrap();
    let before = tower_db::active_talent_plan(&pool, 16, root.boss_id)
        .await
        .unwrap()
        .unwrap();
    assert!(
        !tower_db::activate_talent(
            &pool,
            16,
            root.boss_id,
            before.plan_id,
            root.node_id,
            before.talent_point + 1,
            before.talent_point - root.consume,
        )
        .await
        .unwrap()
    );
    let remaining = activate_talent(&pool, 16, root.boss_id, root.node_id)
        .await
        .unwrap();
    assert_eq!(remaining, before.talent_point - root.consume);
    let restored = reset_talent(&pool, 16, root.boss_id, root.node_id)
        .await
        .unwrap();
    assert_eq!(restored, before.talent_point);
}

#[tokio::test]
async fn fresh_state_comes_from_config_without_live_account_progress() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at) VALUES (15, 'tower', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    database::db::starter_data::load_all_starter_data(&pool, 15)
        .await
        .unwrap();

    let reply = info(&pool, 15).await.unwrap();
    assert_eq!(reply.mop_up_times, Some(8));
    assert!(reply.towers.iter().all(|tower| {
        tower.pass_layer_id == Some(0)
            && tower.history_high_score == Some(0)
            && tower.layer_n_os.is_empty()
    }));
    assert!(reply.assist_bosses.iter().all(|boss| {
        boss.level == Some(1)
            && boss.talent_plans.len() == 4
            && boss.use_talent_plan.unwrap_or_default() > 4
    }));
    assert_eq!(
        sqlx::query_scalar::<_, i32>("SELECT COUNT(*) FROM user_tower_opens")
            .fetch_one(&pool)
            .await
            .unwrap(),
        0
    );
    assert!(!reply.tower_opens.is_empty());
}

#[tokio::test]
async fn abort_finish_reports_the_saved_layer_and_battle_levels() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at) VALUES (17, 'finish', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    database::db::starter_data::load_all_starter_data(&pool, 17)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO user_tower_layers
         (user_id, tower_type, tower_id, layer_id) VALUES (17, 1, 0, 25)",
    )
    .execute(&pool)
    .await
    .unwrap();

    let push = abort_finish_push(
        &pool,
        17,
        &ActiveBattle {
            tower_type: Some(1),
            tower_id: Some(0),
            layer_id: Some(25),
            difficulty: Some(0),
            team_level: Some(180),
            assist_boss_level: Some(10),
            ..Default::default()
        },
    )
    .await
    .unwrap()
    .unwrap();

    assert_eq!(push.score, Some(0));
    assert_eq!(push.boss_level, Some(10));
    assert_eq!(push.team_level, Some(180));
    assert_eq!(push.layer.unwrap().layer_id, Some(25));
}

#[tokio::test]
async fn settle_victory_persists_first_layer_and_builds_finish_push() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at) VALUES (19, 'tower-win', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    database::db::starter_data::load_all_starter_data(&pool, 19)
        .await
        .unwrap();

    let battle = ActiveBattle {
        episode_id: 90000101,
        tower_type: Some(1),
        tower_id: Some(0),
        layer_id: Some(1),
        difficulty: Some(0),
        team_level: Some(165),
        assist_boss_level: Some(10),
        ..Default::default()
    };
    let victory = settle_victory(&pool, 19, &battle).await.unwrap().unwrap();
    let push = victory.push;

    assert_eq!(push.r#type, Some(1));
    assert_eq!(push.tower_id, Some(0));
    assert_eq!(push.layer_id, Some(1));
    let layer = push.layer.expect("cleared layer must be returned");
    assert_eq!(layer.layer_id, Some(1));
    assert_eq!(layer.episode_n_os.len(), 1);
    assert_eq!(layer.episode_n_os[0].episode_id, Some(90000101));
    assert_eq!(layer.episode_n_os[0].status, Some(1));
    assert_eq!(
        tower_db::tower_pass_layer(&pool, 19, 1, 0).await.unwrap(),
        Some(1)
    );
    assert_eq!(victory.first_bonus.len(), 3);
    assert_eq!(
        victory
            .first_bonus
            .iter()
            .map(|item| (item.materil_type, item.materil_id, item.quantity))
            .collect::<Vec<_>>(),
        vec![
            (Some(1), Some(620102), Some(15)),
            (Some(1), Some(620101), Some(200)),
            (Some(1), Some(110103), Some(2)),
        ]
    );
    let granted_620102: i32 =
        sqlx::query_scalar("SELECT quantity FROM items WHERE user_id = 19 AND item_id = 620102")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert!(granted_620102 >= 15);

    let replay = settle_victory(&pool, 19, &battle).await.unwrap().unwrap();
    assert!(replay.first_bonus.is_empty());
    let after_replay_620102: i32 =
        sqlx::query_scalar("SELECT quantity FROM items WHERE user_id = 19 AND item_id = 620102")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(after_replay_620102, granted_620102);

    let layer5 = settle_victory(
        &pool,
        19,
        &ActiveBattle {
            episode_id: 90000501,
            tower_type: Some(1),
            tower_id: Some(0),
            layer_id: Some(5),
            difficulty: Some(0),
            ..Default::default()
        },
    )
    .await
    .unwrap()
    .unwrap();
    let clear_drop_entries: Vec<i32> = layer5
        .first_bonus
        .iter()
        .filter(|item| item.materil_type == Some(2) && item.materil_id == Some(2))
        .filter_map(|item| item.quantity)
        .collect();
    assert_eq!(clear_drop_entries, vec![120]);
}

#[tokio::test]
async fn tower_info_backfills_missing_permanent_tower_for_existing_accounts() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at) VALUES (18, 'legacy', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();

    let first = info(&pool, 18).await.unwrap();
    let permanent = first
        .towers
        .iter()
        .find(|tower| tower.r#type == Some(1) && tower.tower_id == Some(0))
        .expect("permanent tower must be backfilled");
    assert_eq!(permanent.pass_layer_id, Some(0));
    assert!(!first.assist_bosses.is_empty());

    sqlx::query(
        "UPDATE user_towers SET pass_layer_id = 12 WHERE user_id = 18 AND tower_type = 1 AND tower_id = 0",
    )
    .execute(&pool)
    .await
    .unwrap();
    let second = info(&pool, 18).await.unwrap();
    let permanent_after = second
        .towers
        .iter()
        .find(|tower| tower.r#type == Some(1) && tower.tower_id == Some(0))
        .unwrap();
    assert_eq!(permanent_after.pass_layer_id, Some(12));
}

#[tokio::test]
async fn boss_tower_victory_levels_up_assist_boss_and_grants_talent_points() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at) VALUES (23, 'tower-boss', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    database::db::starter_data::load_all_starter_data(&pool, 23)
        .await
        .unwrap();

    // Operatic Reflection (tower_id = 3, boss_id = 3) starts at level 1 with 1 talent point.
    let before = info(&pool, 23).await.unwrap();
    let boss_before = before
        .assist_bosses
        .iter()
        .find(|boss| boss.id == Some(3))
        .unwrap();
    assert_eq!(boss_before.level, Some(1));
    assert_eq!(boss_before.talent_plans[0].talent_point, Some(1));

    // Clearing layer 2 (bossLevel = 2) upgrades boss 3 to level 2 and adds level 2's talentPoint.
    let layer2 = ActiveBattle {
        episode_id: 90100302,
        tower_type: Some(2),
        tower_id: Some(3),
        layer_id: Some(2),
        difficulty: Some(0),
        ..Default::default()
    };
    let victory = settle_victory(&pool, 23, &layer2).await.unwrap().unwrap();
    assert_eq!(victory.push.boss_level, Some(2));
    assert!(!victory.first_bonus.is_empty());

    let after = info(&pool, 23).await.unwrap();
    let boss_after = after
        .assist_bosses
        .iter()
        .find(|boss| boss.id == Some(3))
        .unwrap();
    assert_eq!(boss_after.level, Some(2));
    let expected_points_lv2: i32 = config::configs::get()
        .tower_assist_development(3)
        .filter(|row| row.level <= 2)
        .map(|row| row.talent_point)
        .sum();
    assert_eq!(
        boss_after.talent_plans[0].talent_point,
        Some(expected_points_lv2)
    );

    // Existing account reconciliation: simulate pass_layer_id = 3 while boss level is still 2.
    sqlx::query(
        "UPDATE user_towers SET pass_layer_id = 3
         WHERE user_id = 23 AND tower_type = 2 AND tower_id = 3",
    )
    .execute(&pool)
    .await
    .unwrap();
    let reconciled = info(&pool, 23).await.unwrap();
    let boss_reconciled = reconciled
        .assist_bosses
        .iter()
        .find(|boss| boss.id == Some(3))
        .unwrap();
    assert_eq!(boss_reconciled.level, Some(3));
    let expected_points_lv3: i32 = config::configs::get()
        .tower_assist_development(3)
        .filter(|row| row.level <= 3)
        .map(|row| row.talent_point)
        .sum();
    assert_eq!(
        boss_reconciled.talent_plans[0].talent_point,
        Some(expected_points_lv3)
    );
}
