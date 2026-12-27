use super::*;
use sonettobuf::{FightGroup, StartDungeonRequest};

fn analysis_battle(
    episode: &config::episode::Episode,
    runs: i32,
    group: &FightGroup,
) -> ActiveBattle {
    ActiveBattle {
        chapter_id: episode.chapter_id,
        episode_id: episode.id,
        battle_id: episode.battle_id,
        multiplication: Some(runs),
        start_request: Some(StartDungeonRequest {
            chapter_id: Some(episode.chapter_id),
            episode_id: Some(episode.id),
            multiplication: Some(runs),
            fight_group: Some(group.clone()),
            ..Default::default()
        }),
        ..Default::default()
    }
}

async fn activity(pool: &SqlitePool, player_id: i64) -> i32 {
    sqlx::query_scalar("SELECT quantity FROM currencies WHERE user_id = ? AND currency_id = 4")
        .bind(player_id)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn pneuma_activity_uses_shared_daily_chances_and_refunds_the_paid_cost() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    let player_id = 42;
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at) VALUES (?, 'pneuma', 0, 0)",
    )
    .bind(player_id)
    .execute(&pool)
    .await
    .unwrap();
    database::db::starter_data::load_all_starter_data(&pool, player_id)
        .await
        .unwrap();
    sqlx::query("UPDATE currencies SET quantity = 0 WHERE user_id = ? AND currency_id = 4")
        .bind(player_id)
        .execute(&pool)
        .await
        .unwrap();

    let group = FightGroup {
        hero_list: sqlx::query_scalar(
            "SELECT uid FROM heroes WHERE user_id = ? ORDER BY uid LIMIT 4",
        )
        .bind(player_id)
        .fetch_all(&pool)
        .await
        .unwrap(),
        cloth_id: Some(1),
        ..Default::default()
    };
    let sixth = configs::get().episode.get(60106).unwrap();
    let seventh = configs::get().episode.get(60107).unwrap();
    let mut rejected = analysis_battle(sixth, 4, &group);
    assert!(matches!(
        rejected.activate_dungeon(&pool, player_id, sixth).await,
        Err(AppError::Logic(logic::LogicError::InsufficientCurrency))
    ));
    assert!(
        battle_db::load_active_fight(&pool, player_id)
            .await
            .unwrap()
            .is_none()
    );

    let mut free = analysis_battle(sixth, 2, &group);
    free.activate_dungeon(&pool, player_id, sixth)
        .await
        .unwrap();
    settle_failed(&pool, player_id, &free, false).await.unwrap();
    assert_eq!(activity(&pool, player_id).await, 0);

    sqlx::query("UPDATE currencies SET quantity = 100 WHERE user_id = ? AND currency_id = 4")
        .bind(player_id)
        .execute(&pool)
        .await
        .unwrap();
    let mut mixed = analysis_battle(sixth, 4, &group);
    mixed
        .activate_dungeon(&pool, player_id, sixth)
        .await
        .unwrap();
    assert_eq!(activity(&pool, player_id).await, 100);
    let ActiveFightRestore::Active(restored) =
        restore_active_fight(&pool, player_id).await.unwrap()
    else {
        panic!("expected the mixed batch to reconnect");
    };
    assert_eq!(activity(&pool, player_id).await, 100);
    settle_refund(&pool, player_id, &restored, false)
        .await
        .unwrap();
    assert_eq!(activity(&pool, player_id).await, 100);

    let mut mixed = analysis_battle(sixth, 4, &group);
    mixed
        .activate_dungeon(&pool, player_id, sixth)
        .await
        .unwrap();
    let settlement = settle_active(
        &pool,
        player_id,
        &mixed,
        DungeonCompletion {
            star: 2,
            total_round: 1,
            multiplier: 4,
            fight_group: None,
        },
        &Default::default(),
    )
    .await
    .unwrap();
    assert_eq!(settlement.cost.currency_ids, [(4, -50)]);
    // 100 starting stamina - 50 paid for 2 non-free runs + 100 from leveling 1 -> 3
    assert_eq!(activity(&pool, player_id).await, 150);
    let [daily] = settlement.dungeon_update.chapter_type_nums.as_slice() else {
        panic!("expected one chapter allowance");
    };
    assert_eq!(daily.today_pass_num, Some(4));
    assert_eq!(daily.today_total_num, Some(2));

    let before_paid = activity(&pool, player_id).await;
    let mut paid = analysis_battle(seventh, 2, &group);
    paid.activate_dungeon(&pool, player_id, seventh)
        .await
        .unwrap();
    assert_eq!(activity(&pool, player_id).await, before_paid);
    let record = battle_db::load_active_fight(&pool, player_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(record.entry_cost, "{}");
    sqlx::query("UPDATE currencies SET quantity = ? WHERE user_id = ? AND currency_id = 4")
        .bind(before_paid - 50)
        .bind(player_id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("UPDATE fight_instances SET entry_cost = '' WHERE id = ?")
        .bind(record.id)
        .execute(&pool)
        .await
        .unwrap();
    let ActiveFightRestore::Active(legacy) = restore_active_fight(&pool, player_id).await.unwrap()
    else {
        panic!("expected the legacy batch to reconnect");
    };
    settle_refund(&pool, player_id, &legacy, false)
        .await
        .unwrap();
    assert_eq!(activity(&pool, player_id).await, before_paid);
}
