use super::*;
use crate::summon::{commands::summon_info, visible_pools_at};

#[tokio::test]
async fn boon_discount_is_spent_only_with_a_successful_discounted_ten_pull() {
    let data = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data);
    let db = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&db).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at) VALUES (1, 'test', 0, 0)",
    )
    .execute(&db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO items (user_id, item_id, quantity) VALUES (1, 140001, 16), (1, 140070, 1)",
    )
    .execute(&db)
    .await
    .unwrap();

    let pool_id = 39111;
    let manager = SummonManager::new(1);
    manager
        .choose_multi_up_hero(&db, pool_id, vec![3139, 3132, 3127])
        .await
        .unwrap();
    let visible = visible_pools_at(1_796_119_200);
    let refresh = || async {
        summon::sync_summon_pools(&db, 1, &visible).await.unwrap();
        let info = summon_info(&db, 1, &visible).await.unwrap();
        info.pool_infos
            .into_iter()
            .find(|info| info.pool_id == Some(pool_id))
            .unwrap()
    };
    let items = UserItemModel::new(1, db.clone());
    let unilogs = || async { items.get_item(140001).await.unwrap().unwrap().quantity };

    manager.summon(&db, pool_id, None, None, 1).await.unwrap();
    assert_eq!(unilogs().await, 15);
    assert_eq!(refresh().await.discount_time, Some(1));
    manager.summon(&db, pool_id, None, None, 10).await.unwrap();
    assert_eq!(unilogs().await, 15);
    assert_eq!(items.get_item(140070).await.unwrap().unwrap().quantity, 0);
    assert_eq!(refresh().await.discount_time, Some(1));

    sqlx::query(
        "CREATE TRIGGER fail_summon BEFORE INSERT ON user_summon_history
         BEGIN SELECT RAISE(ABORT, 'test summon failure'); END",
    )
    .execute(&db)
    .await
    .unwrap();
    assert!(manager.summon(&db, pool_id, None, None, 10).await.is_err());
    assert_eq!(unilogs().await, 15);
    let failed = refresh().await;
    assert_eq!(failed.discount_time, Some(1));
    assert_eq!(failed.summon_count, Some(11));
    sqlx::query("DROP TRIGGER fail_summon")
        .execute(&db)
        .await
        .unwrap();

    let tables = config::configs::get();
    let banner = tables.summon_pool.get(pool_id).unwrap();
    let earlier_quote = crate::summon::cost::quote(&db, 1, banner, 10)
        .await
        .unwrap();
    let stale = crate::summon::cost::quote(&db, 1, banner, 10)
        .await
        .unwrap();
    assert_eq!(earlier_quote.discount, Some(1));
    assert_eq!(stale.discount, earlier_quote.discount);

    manager.summon(&db, pool_id, None, None, 10).await.unwrap();
    assert_eq!(unilogs().await, 10);
    let mut tx = db.begin().await.unwrap();
    assert!(
        !summon::use_discount_in_transaction(&mut tx, 1, pool_id, stale.discount.unwrap())
            .await
            .unwrap()
    );
    tx.rollback().await.unwrap();
    let ripples = tables.summon_pool.get(39112).unwrap();
    let quote = crate::summon::cost::quote(&db, 1, ripples, 10)
        .await
        .unwrap();
    assert_eq!(quote.discount, Some(1));
    assert_eq!(quote.cost.items, [(140001, 7)]);

    // Partial Ripples Unitones (< 7) split with Unilog under the 7-pull discount.
    sqlx::query("INSERT INTO items (user_id, item_id, quantity) VALUES (1, 140120, 3)")
        .execute(&db)
        .await
        .unwrap();
    let split_quote = crate::summon::cost::quote(&db, 1, ripples, 10)
        .await
        .unwrap();
    assert_eq!(split_quote.discount, Some(1));
    assert_eq!(split_quote.cost.items, [(140120, 3), (140001, 4)]);

    // A Decatone (cost 1) bypasses the Unitone/Unilog discount without spending it.
    sqlx::query("INSERT INTO items (user_id, item_id, quantity) VALUES (1, 140134, 1)")
        .execute(&db)
        .await
        .unwrap();
    let decatone_quote = crate::summon::cost::quote(&db, 1, ripples, 10)
        .await
        .unwrap();
    assert_eq!(decatone_quote.discount, None);
    assert_eq!(decatone_quote.cost.items, [(140134, 1)]);
    sqlx::query("DELETE FROM items WHERE user_id = 1 AND item_id IN (140120, 140134)")
        .execute(&db)
        .await
        .unwrap();
    let discounted = refresh().await;
    assert_eq!(discounted.discount_time, Some(0));
    assert_eq!(discounted.summon_count, Some(21));
    manager.summon(&db, pool_id, None, None, 10).await.unwrap();
    assert_eq!(unilogs().await, 0);
    assert_eq!(refresh().await.discount_time, Some(0));
}
