use super::power::is_item_expired;
use super::{
    auto_use_expired_power_items, buy_power, currency_list, exchange_diamond,
    exchange_same_currency, item_list, item_rewards, pop_exchange_same_currency, use_insight_item,
    use_items, use_power_item,
};
use common::time::ServerTime;
use database::models::game::heros::{InsightUpgrade, UserHeroModel};
use sonettobuf::M2qEntry;
use sqlx::SqlitePool;
use std::path::{Path, PathBuf};

fn init_config() {
    let data = std::env::var_os("ENIGMA_BATTLE_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("../data/excel2json"));
    config::init(data.to_str().unwrap()).unwrap();
}

#[test]
fn selector_preserves_selected_reward_type_by_index() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);

    let rewards = item_rewards(481020, 1, Some(0)).unwrap();

    assert_eq!(rewards.heroes, vec![(3010, 1)]);
    assert!(rewards.items.is_empty());
}

#[test]
fn selector_preserves_selected_reward_type_by_target_id() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);

    let rewards = item_rewards(481022, 1, Some(3103)).unwrap();

    assert_eq!(rewards.heroes, vec![(3103, 1)]);
    assert!(rewards.items.is_empty());
}

#[test]
fn raw_hero_selector_uses_target_id_as_hero() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);

    let rewards = item_rewards(520010, 1, Some(3020)).unwrap();

    assert_eq!(rewards.heroes, vec![(3020, 1)]);
    assert!(rewards.items.is_empty());
}

#[test]
fn insight_packages_roll_configured_materials_for_each_tier() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let tables = config::configs::get();

    for (package_id, expected_rare) in [
        (491003, 1),
        (491004, 2),
        (491007, 3),
        (491010, 4),
        (491011, 5),
    ] {
        let rewards = item_rewards(package_id, 12, Some(0)).unwrap();
        let total: i32 = rewards.items.iter().map(|(_, count)| *count).sum();
        assert_eq!(total, 12, "package {package_id}");
        for &(item_id, count) in &rewards.items {
            assert!(count > 0);
            let item = tables.item.get(item_id as i32).unwrap();
            assert_eq!(item.sub_type, 11);
            assert_eq!(item.rare, expected_rare);
            assert!(!(115_000..116_000).contains(&item.id));
        }
    }

    let crystal = item_rewards(491005, 5, Some(0)).unwrap();
    assert_eq!(crystal.items.iter().map(|(_, c)| *c).sum::<i32>(), 5);
    for &(item_id, _) in &crystal.items {
        let item = tables.item.get(item_id as i32).unwrap();
        assert_eq!(item.sub_type, 12);
        assert_eq!(item.rare, 5);
    }

    assert_eq!(
        item_rewards(501016, 2, Some(0)).unwrap().currencies,
        vec![(3, 200_000)]
    );
    assert_eq!(
        item_rewards(501013, 2, Some(0)).unwrap().currencies,
        vec![(3, 1_000_000)]
    );
    assert_eq!(
        item_rewards(501014, 3, Some(0)).unwrap().currencies,
        vec![(5, 300_000)]
    );
    assert_eq!(
        item_rewards(501015, 2, Some(0)).unwrap().currencies,
        vec![(5, 1_000_000)]
    );
    assert!(item_rewards(491008, 1, Some(0)).is_err());
}

#[test]
fn common_and_optional_gifts_grant_all_or_validated_choices() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);

    let common = item_rewards(501001, 2, Some(0)).unwrap();
    assert_eq!(common.items.len(), 5);
    assert!(common.items.iter().all(|(_, count)| *count == 2));

    let exquisite = item_rewards(510010, 3, Some(111104)).unwrap();
    assert_eq!(exquisite.items, vec![(111104, 3)]);
    assert!(item_rewards(510010, 1, Some(115013)).is_err());
    assert!(item_rewards(510010, 1, Some(140001)).is_err());
    assert!(item_rewards(510010, 1, Some(0)).is_err());

    let mystical = item_rewards(530001, 2, Some(111006)).unwrap();
    assert_eq!(mystical.items, vec![(111006, 2)]);
    assert!(item_rewards(530001, 1, Some(111104)).is_err());
}

#[tokio::test]
async fn use_insight_package_consumes_package_and_persists_rolled_materials() {
    init_config();
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (33, 'insight-pkg', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO items (user_id, item_id, quantity) VALUES (33, 491010, 4)")
        .execute(&pool)
        .await
        .unwrap();

    let (_, changed, consumed, material_changes) = use_items(
        &pool,
        33,
        vec![M2qEntry {
            material_id: Some(491010),
            quantity: Some(3),
            ..Default::default()
        }],
        Some(0),
    )
    .await
    .unwrap();

    assert_eq!(consumed, vec![491010]);
    assert!(!changed.item_ids.is_empty());
    assert!(!changed.item_ids.contains(&0));
    let total_gained: i32 = material_changes.iter().map(|(_, _, qty)| *qty).sum();
    assert_eq!(total_gained, 3);

    let remaining: i32 =
        sqlx::query_scalar("SELECT quantity FROM items WHERE user_id = 33 AND item_id = 491010")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(remaining, 1);

    let zero_rows: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM items WHERE user_id = 33 AND item_id = 0")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(zero_rows, 0);
}

#[test]
fn item_expiry_uses_server_local_time_and_preserves_unknown_values() {
    let expiry = 1_786_615_199_000;

    assert!(!is_item_expired("2026-08-13 04:59:59", expiry - 1));
    assert!(is_item_expired("2026-08-13 04:59:59", expiry));
    assert!(is_item_expired("2024-12-12 5:00:00", i64::MAX));
    assert!(is_item_expired("2024-2-22 05:00:00", i64::MAX));
    assert!(!is_item_expired("", i64::MAX));
    assert!(!is_item_expired("not a datetime", i64::MAX));
}

#[tokio::test]
async fn item_list_omits_expired_and_zero_quantity_ordinary_rows_without_purging() {
    init_config();
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (29, 'item-list-expiry', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO items (user_id, item_id, quantity)
         VALUES
             (29, 823851, 1),
             (29, 140141, 1),
             (29, 622209, 1),
             (29, 622210, 1),
             (29, 481020, 0),
             (29, 481022, 1)",
    )
    .execute(&pool)
    .await
    .unwrap();

    let reply = item_list(&pool, 29).await.unwrap();

    assert_eq!(
        reply
            .items
            .iter()
            .map(|item| item.item_id)
            .collect::<Vec<_>>(),
        vec![Some(481022)]
    );
    let rows: Vec<(i64, i32)> =
        sqlx::query_as("SELECT item_id, quantity FROM items WHERE user_id = 29 ORDER BY item_id")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(
        rows,
        vec![
            (140141, 1),
            (481020, 0),
            (481022, 1),
            (622209, 1),
            (622210, 1),
            (823851, 1),
        ]
    );
}

#[tokio::test]
async fn equipment_level_item_consumes_once_and_maxes_the_configured_target() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
             VALUES (24, 'equip-level-item', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO items (user_id, item_id, quantity) VALUES (24, 3858201, 1)")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO equipment
                (uid, user_id, equip_id, level, exp, break_lv, count, is_lock, refine_lv,
                 created_at, updated_at)
             VALUES (99, 24, 1572, 1, 0, 0, 1, 1, 5, 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();

    use_items(
        &pool,
        24,
        vec![M2qEntry {
            material_id: Some(3858201),
            quantity: Some(1),
            ..Default::default()
        }],
        Some(99),
    )
    .await
    .unwrap();

    let equip: (i32, i32, i32) =
        sqlx::query_as("SELECT level, break_lv, refine_lv FROM equipment WHERE uid = 99")
            .fetch_one(&pool)
            .await
            .unwrap();
    let quantity: i32 =
        sqlx::query_scalar("SELECT quantity FROM items WHERE user_id = 24 AND item_id = 3858201")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(equip, (60, 3, 5));
    assert_eq!(quantity, 0);
}

#[tokio::test]
async fn power_item_use_updates_the_owned_stack_and_stamina_together() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at) VALUES (21, 'power', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO power_items (uid, user_id, item_id, quantity, expire_time, created_at)
             VALUES (31, 21, 20, 2, 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();

    let (_, updates) = use_power_item(&pool, 21, 31).await.unwrap();

    assert_eq!(updates[0].quantity, Some(1));
    let stamina: i32 = sqlx::query_scalar(
        "SELECT quantity FROM currencies WHERE user_id = 21 AND currency_id = 4",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(stamina, 60);
}

#[tokio::test]
async fn starter_power_matches_level_cap_and_recovers_while_offline() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (31, 'power-recovery', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    database::db::starter_data::load_all_starter_data(&pool, 31)
        .await
        .unwrap();

    let initial = currency_list(
        &pool,
        31,
        vec![database::db::game::currencies::POWER_CURRENCY_ID],
    )
    .await
    .unwrap();
    assert_eq!(initial.currency_list[0].quantity, Some(170));

    let power = config::configs::get()
        .currency
        .get(database::db::game::currencies::POWER_CURRENCY_ID)
        .unwrap();
    let interval = i64::from(power.recover_time) * 1_000;
    let last_recover_time = ServerTime::now_ms() - interval * 3;
    sqlx::query(
        "UPDATE currencies
         SET quantity = 100, last_recover_time = ?
         WHERE user_id = 31 AND currency_id = ?",
    )
    .bind(last_recover_time)
    .bind(database::db::game::currencies::POWER_CURRENCY_ID)
    .execute(&pool)
    .await
    .unwrap();

    let recovered = currency_list(
        &pool,
        31,
        vec![database::db::game::currencies::POWER_CURRENCY_ID],
    )
    .await
    .unwrap();
    assert_eq!(recovered.currency_list[0].quantity, Some(103));
    assert_eq!(
        recovered.currency_list[0].last_recover_time,
        Some((last_recover_time + interval * 3) as u64)
    );

    let spend_time = ServerTime::now_ms();
    sqlx::query(
        "UPDATE currencies
         SET quantity = 0, last_recover_time = ?
         WHERE user_id = 31 AND currency_id = ?",
    )
    .bind(spend_time - interval * 3)
    .bind(database::db::game::currencies::POWER_CURRENCY_ID)
    .execute(&pool)
    .await
    .unwrap();
    let mut tx = pool.begin().await.unwrap();
    assert!(
        database::db::game::currencies::consume_currency_in_transaction(
            &mut tx,
            31,
            database::db::game::currencies::POWER_CURRENCY_ID,
            2,
            spend_time,
        )
        .await
        .unwrap()
    );
    tx.commit().await.unwrap();
    let remaining: i32 = sqlx::query_scalar(
        "SELECT quantity FROM currencies WHERE user_id = 31 AND currency_id = ?",
    )
    .bind(database::db::game::currencies::POWER_CURRENCY_ID)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(remaining, 1);
}

#[tokio::test]
async fn diamond_exchange_moves_the_requested_amount_atomically() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at) VALUES (22, 'diamond', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO currencies (user_id, currency_id, quantity, last_recover_time, expired_time)
             VALUES (22, 1, 100, 0, 0), (22, 2, 10, 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();

    exchange_diamond(&pool, 22, 30, 1).await.unwrap();

    let quantities: Vec<(i32, i32)> = sqlx::query_as(
        "SELECT currency_id, quantity FROM currencies WHERE user_id = 22 ORDER BY currency_id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(quantities, vec![(1, 70), (2, 40)]);
}

#[tokio::test]
async fn power_purchase_uses_the_next_configured_price() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at) VALUES (23, 'buy-power', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO player_state (player_id, created_at, updated_at) VALUES (23, 0, 0)")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO currencies (user_id, currency_id, quantity, last_recover_time, expired_time)
             VALUES (23, 2, 200, ?, 0), (23, 4, 0, ?, 0)",
    )
    .bind(ServerTime::now_ms())
    .bind(ServerTime::now_ms())
    .execute(&pool)
    .await
    .unwrap();

    let (first, _) = buy_power(&pool, 23).await.unwrap();
    let (second, _) = buy_power(&pool, 23).await.unwrap();

    assert_eq!(first.can_buy_count, Some(7));
    assert_eq!(second.can_buy_count, Some(6));
    let quantities: Vec<(i32, i32)> = sqlx::query_as(
        "SELECT currency_id, quantity FROM currencies WHERE user_id = 23 ORDER BY currency_id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(quantities, vec![(2, 50), (4, 200)]);
}

#[tokio::test]
async fn exchange_popup_state_stays_on_the_currency_row() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at) VALUES (24, 'exchange', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO currencies (user_id, currency_id, quantity, last_recover_time, expired_time)
             VALUES (24, 28, 0, 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();

    pop_exchange_same_currency(&pool, 24, vec![28])
        .await
        .unwrap();
    let reply = exchange_same_currency(&pool, 24).await.unwrap();

    assert_eq!(
        reply
            .currency_exchanges
            .iter()
            .find(|row| row.currency_id == Some(28))
            .and_then(|row| row.is_poped),
        Some(1)
    );
}

#[tokio::test]
async fn expired_power_conversion_rolls_back_when_the_set_changed() {
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (25, 'expired-power-race', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO power_items (uid, user_id, item_id, quantity, expire_time, created_at)
         VALUES (41, 25, 20, 1, 1, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();

    assert!(
        !database::db::game::items::convert_expired_power_items(&pool, 25, &[41, 42], 4, 60)
            .await
            .unwrap()
    );

    let remaining: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM power_items WHERE user_id = 25")
        .fetch_one(&pool)
        .await
        .unwrap();
    let stamina: Option<i32> = sqlx::query_scalar(
        "SELECT quantity FROM currencies WHERE user_id = 25 AND currency_id = 4",
    )
    .fetch_optional(&pool)
    .await
    .unwrap();
    assert_eq!(remaining, 1);
    assert_eq!(stamina, None);
}

#[tokio::test]
async fn expired_power_conversion_stops_at_the_configured_stamina_limit() {
    init_config();
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (27, 'expired-power-limit', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO currencies
             (user_id, currency_id, quantity, last_recover_time, expired_time)
         VALUES (27, 4, 1580, ?, 0)",
    )
    .bind(ServerTime::now_ms())
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO power_items (uid, user_id, item_id, quantity, expire_time, created_at)
         VALUES (43, 27, 20, 1, 1, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();

    let reply = auto_use_expired_power_items(&pool, 27).await.unwrap();

    assert_eq!(reply.used, Some(true));
    let stamina: i32 = sqlx::query_scalar(
        "SELECT quantity FROM currencies WHERE user_id = 27 AND currency_id = 4",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    let remaining: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM power_items WHERE user_id = 27")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(stamina, 1600);
    assert_eq!(remaining, 0);
}

#[tokio::test]
async fn insight_item_rolls_back_when_hero_progress_changed() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (26, 'insight-race', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    let heroes = UserHeroModel::new(26, pool.clone());
    heroes.create_hero(3003).await.unwrap();
    sqlx::query(
        "INSERT INTO insight_items (uid, user_id, item_id, quantity, expire_time)
         VALUES (51, 26, 1, 1, 9999999999)",
    )
    .execute(&pool)
    .await
    .unwrap();

    assert!(
        !heroes
            .apply_insight_item(InsightUpgrade {
                item_uid: 51,
                item_id: 1,
                hero_id: 3003,
                current_rank: 2,
                current_level: 1,
                target_rank: 2,
                target_level: 1,
            })
            .await
            .unwrap()
    );

    let quantity: i32 = sqlx::query_scalar("SELECT quantity FROM insight_items WHERE uid = 51")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(quantity, 1);
}

#[tokio::test]
async fn multi_item_use_rolls_back_when_any_cost_is_missing() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (27, 'multi-item-race', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("INSERT INTO items (user_id, item_id, quantity) VALUES (27, 481020, 1)")
        .execute(&pool)
        .await
        .unwrap();

    assert!(
        use_items(
            &pool,
            27,
            vec![
                M2qEntry {
                    material_id: Some(481020),
                    quantity: Some(1),
                    ..Default::default()
                },
                M2qEntry {
                    material_id: Some(481022),
                    quantity: Some(1),
                    ..Default::default()
                },
            ],
            None,
        )
        .await
        .is_err()
    );

    let quantity: i32 =
        sqlx::query_scalar("SELECT quantity FROM items WHERE user_id = 27 AND item_id = 481020")
            .fetch_one(&pool)
            .await
            .unwrap();
    let heroes: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM heroes WHERE user_id = 27")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(quantity, 1);
    assert_eq!(heroes, 0);
}

#[tokio::test]
async fn insight_item_rejects_expired_empty_and_wrong_rarity_items() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (28, 'insight-validation', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    UserHeroModel::new(28, pool.clone())
        .create_hero(3003)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO insight_items (uid, user_id, item_id, quantity, expire_time)
         VALUES
             (61, 28, 489094, 1, 1),
             (62, 28, 489094, 0, 9999999999),
             (63, 28, 489093, 1, 9999999999)",
    )
    .execute(&pool)
    .await
    .unwrap();

    for uid in [61, 62, 63] {
        assert!(use_insight_item(&pool, 28, uid, 3003).await.is_err());
    }
    let quantities: Vec<i32> =
        sqlx::query_scalar("SELECT quantity FROM insight_items WHERE user_id = 28 ORDER BY uid")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(quantities, vec![1, 0, 1]);
}

#[tokio::test]
async fn item_snapshots_return_all_power_and_insight_uids_with_active_newest_last() {
    init_config();
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (30, 'snapshot-multi-uid', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    let items = super::UserItemModel::new(30, pool.clone());
    // Seed a previously consumed Path of Precognition (quantity = 0) before granting two new ones.
    sqlx::query(
        "INSERT INTO insight_items (uid, user_id, item_id, quantity, expire_time)
         VALUES (1, 30, 489094, 0, 2000000000)",
    )
    .execute(&pool)
    .await
    .unwrap();
    items.create_insight_items(vec![(489094, 2)]).await.unwrap();
    items.create_power_items(vec![(1001, 2)]).await.unwrap();

    let changes = super::InventoryManager::new(30)
        .item_snapshots(&pool, Vec::new(), vec![1001, 1001], vec![489094, 489094])
        .await
        .unwrap();

    assert_eq!(changes.insight_items.len(), 3);
    assert_eq!(changes.insight_items[0].uid, Some(1));
    assert_eq!(changes.insight_items[0].quantity, Some(0));
    assert_eq!(changes.insight_items[1].quantity, Some(1));
    assert_eq!(changes.insight_items[2].quantity, Some(1));
    assert!(changes.insight_items[2].uid > changes.insight_items[1].uid);

    assert_eq!(changes.power_items.len(), 2);
    assert!(
        changes
            .power_items
            .iter()
            .all(|item| item.item_id == Some(1001) && item.quantity == Some(1))
    );
    assert!(changes.power_items[1].uid > changes.power_items[0].uid);
}

#[tokio::test]
async fn cocoon_of_myths_37_unlocks_and_maxes_euphoria_and_converts_when_maxed() {
    init_config();
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (31, 'cocoon-37', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    let heroes = UserHeroModel::new(31, pool.clone());
    heroes.create_hero(3066).await.unwrap();
    heroes.set_rank_and_level(3066, 4, 150).await.unwrap();
    heroes.create_hero(3052).await.unwrap();
    heroes.set_rank_and_level(3052, 4, 150).await.unwrap();
    sqlx::query("INSERT INTO items (user_id, item_id, quantity) VALUES (31, 644001, 2)")
        .execute(&pool)
        .await
        .unwrap();

    let manager = super::InventoryManager::new(31);
    let entry = || {
        vec![sonettobuf::M2qEntry {
            material_id: Some(644001),
            quantity: Some(1),
            time: None,
        }]
    };

    // Cannot use Cocoon of Myths - 37 on another hero's stone (e.g. 305201).
    assert!(
        manager
            .use_items(&pool, entry(), Some(305201))
            .await
            .is_err()
    );
    // Cannot convert before 37 is maxed.
    assert!(manager.use_items(&pool, entry(), Some(0)).await.is_err());

    // Using 644001 on 306601 consumes 1 item, maxes Euphoria to rank 4 level 10, unlocks and equips 306601.
    let (reply, changed, consumed, material_changes) = manager
        .use_items(&pool, entry(), Some(306601))
        .await
        .unwrap();
    assert_eq!(reply.target_id, Some(306601));
    assert_eq!(changed.hero_ids, vec![3066]);
    assert_eq!(consumed, vec![644001]);
    assert!(material_changes.is_empty());

    let updated = heroes.get_hero(3066).await.unwrap();
    assert_eq!(updated.record.destiny_rank, 4);
    assert_eq!(updated.record.destiny_level, 10);
    assert_eq!(updated.record.destiny_stone, 306601);
    assert!(updated.destiny_stone_unlocks.contains(&306601));
    assert_eq!(
        super::UserItemModel::new(31, pool.clone())
            .get_item(644001)
            .await
            .unwrap()
            .unwrap()
            .quantity,
        1
    );

    // Once 37 is maxed and unlocked, using 644001 with target_id=0 converts it into Cocoon of Myths (642801).
    let (convert_reply, convert_changed, convert_consumed, convert_materials) =
        manager.use_items(&pool, entry(), Some(0)).await.unwrap();
    assert_eq!(convert_reply.target_id, Some(0));
    assert_eq!(convert_changed.item_ids, vec![642801]);
    assert_eq!(convert_consumed, vec![644001]);
    assert_eq!(convert_materials, vec![(1, 642801, 1)]);

    let items = super::UserItemModel::new(31, pool.clone());
    assert_eq!(items.get_item(644001).await.unwrap().unwrap().quantity, 0);
    assert_eq!(items.get_item(642801).await.unwrap().unwrap().quantity, 1);

    // Generic Cocoon of Myths (642801) works on any eligible non-ignored stone (e.g. 305201).
    let (_, generic_changed, generic_consumed, _) = manager
        .use_items(
            &pool,
            vec![sonettobuf::M2qEntry {
                material_id: Some(642801),
                quantity: Some(1),
                time: None,
            }],
            Some(305201),
        )
        .await
        .unwrap();
    assert_eq!(generic_changed.hero_ids, vec![3052]);
    assert_eq!(generic_consumed, vec![642801]);
    let hero_3052 = heroes.get_hero(3052).await.unwrap();
    assert_eq!(hero_3052.record.destiny_rank, 4);
    assert_eq!(hero_3052.record.destiny_level, 10);
    assert_eq!(hero_3052.record.destiny_stone, 305201);
    assert!(hero_3052.destiny_stone_unlocks.contains(&305201));
}

#[tokio::test]
async fn expire_and_talent_items_grant_stack_list_and_snapshot() {
    init_config();
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (32, 'expire-talent', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();

    let reward_mgr = crate::reward::RewardManager::new(32);
    let first = reward_mgr
        .apply(
            &pool,
            crate::reward::parse("29#2929001#1|31#490001#1|31#490002#2"),
        )
        .await
        .unwrap();
    assert_eq!(first.expire_item_ids, vec![2929001]);
    assert_eq!(first.talent_item_ids, vec![490001, 490002]);

    // Second grant in same week stacks onto the same expire_items row (quantity -> 2).
    let second = reward_mgr
        .apply(&pool, crate::reward::parse("29#2929001#1"))
        .await
        .unwrap();
    assert_eq!(second.expire_item_ids, vec![2929001]);

    let inv = super::InventoryManager::new(32);
    let list = inv.item_list(&pool).await.unwrap();
    assert_eq!(list.expire_items.len(), 1);
    assert_eq!(list.expire_items[0].item_id, Some(2929001));
    assert_eq!(list.expire_items[0].quantity, Some(2));
    assert!(list.expire_items[0].expire_time.unwrap_or_default() > 0);

    assert_eq!(list.talent_items.len(), 2);
    assert!(
        list.talent_items
            .iter()
            .any(|item| item.talent_item_id == Some(490001)
                && item.quantity == Some(1)
                && item.expire_time.unwrap_or_default() > 0)
    );
    assert!(
        list.talent_items
            .iter()
            .any(|item| item.talent_item_id == Some(490002)
                && item.quantity == Some(2)
                && item.expire_time == Some(0))
    );

    let snapshot = inv
        .item_snapshots_all(
            &pool,
            Vec::new(),
            Vec::new(),
            Vec::new(),
            vec![2929001],
            vec![490001],
        )
        .await
        .unwrap();
    assert_eq!(snapshot.expire_items.len(), 1);
    assert_eq!(snapshot.expire_items[0].quantity, Some(2));
    assert_eq!(snapshot.talent_items.len(), 1);
    assert_eq!(snapshot.talent_items[0].talent_item_id, Some(490001));
}
