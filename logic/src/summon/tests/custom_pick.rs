use super::*;
use crate::summon::{GachaState, build_gacha_pool, visible_pools_at};
use rand::{SeedableRng, rngs::StdRng};

#[tokio::test]
async fn boon_of_the_water_uses_only_the_three_saved_six_stars() {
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

    let pool_id = 39111;
    let picks = vec![3139, 3132, 3127];
    let manager = SummonManager::new(1);
    let visible = visible_pools_at(1_796_119_200);
    let info = crate::summon::commands::summon_info(&db, 1, &visible)
        .await
        .unwrap();
    let initial = info
        .pool_infos
        .iter()
        .find(|info| info.pool_id == Some(pool_id))
        .unwrap();
    assert_eq!(initial.sp_pool_info.as_ref().unwrap().r#type, Some(7));
    assert!(build_gacha_pool(pool_id, None).is_err());

    for invalid in [
        vec![3139, 3132],
        vec![3139, 3139, 3127],
        vec![3139, 3132, 3010],
    ] {
        assert!(
            manager
                .choose_multi_up_hero(&db, pool_id, invalid)
                .await
                .is_err()
        );
    }
    let chosen = manager
        .choose_multi_up_hero(&db, pool_id, picks.clone())
        .await
        .unwrap();
    assert_eq!(chosen.hero_ids, picks);
    assert!(
        manager
            .choose_enhanced_pool_hero(&db, pool_id, 3139)
            .await
            .is_err()
    );
    let info = crate::summon::commands::summon_info(&db, 1, &visible)
        .await
        .unwrap();
    let refreshed = info
        .pool_infos
        .into_iter()
        .find(|info| info.pool_id == Some(pool_id))
        .unwrap();
    assert_eq!(refreshed.sp_pool_info.unwrap().up_hero_ids, picks);

    let config = config::get();
    let saved = summon::get_sp_pool_info(&db, 1, pool_id)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(saved.up_hero_ids, picks);
    let rules = GachaRules::from_pool(config.summon_pool.get(pool_id).unwrap()).unwrap();
    let gacha = build_gacha_pool(pool_id, Some(&saved)).unwrap();
    let mut rng = StdRng::seed_from_u64(39111);
    for _ in 0..64 {
        let mut state = GachaState {
            pity_6: 69,
            up_guaranteed: false,
            first_ssr_guaranteed: false,
        };
        assert!(picks.contains(&state.single_pull(&rules, &gacha, &mut rng, false).hero_id));
        assert!(!state.up_guaranteed);
        assert!(picks.contains(&gacha.choose_config_rarity(5, &mut rng).unwrap()));
    }

    let other_id = 34161;
    let offered: Vec<_> = config
        .summon_entries(other_id)
        .filter(|row| row.rare == 5)
        .flat_map(|row| parse_ids(&row.summon_id))
        .collect();
    manager
        .choose_multi_up_hero(&db, other_id, offered[..2].to_vec())
        .await
        .unwrap();
    let saved = summon::get_sp_pool_info(&db, 1, other_id)
        .await
        .unwrap()
        .unwrap();
    let rules = GachaRules::from_pool(config.summon_pool.get(other_id).unwrap()).unwrap();
    let gacha = build_gacha_pool(other_id, Some(&saved)).unwrap();
    assert!((0..64).any(|_| {
        let mut state = GachaState {
            pity_6: 69,
            up_guaranteed: false,
            first_ssr_guaranteed: false,
        };
        !saved
            .up_hero_ids
            .contains(&state.single_pull(&rules, &gacha, &mut rng, false).hero_id)
    }));

    let limited_id = 37181;
    let limited = config.summon_pool.get(limited_id).unwrap();
    assert!(
        manager
            .choose_multi_up_hero(&db, limited_id, vec![3092])
            .await
            .is_err()
    );
    let limited_pick = parse_ids(&limited.param2)[0];
    assert!(
        manager
            .choose_multi_up_hero(&db, limited_id, vec![limited_pick])
            .await
            .is_ok()
    );
}

#[tokio::test]
async fn ripples_on_the_water_guarantees_first_six_star_per_pool_then_uses_regular_rule() {
    let data = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data);
    let db = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&db).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at) VALUES (2, 'ripples', 0, 0)",
    )
    .execute(&db)
    .await
    .unwrap();
    sqlx::query("INSERT INTO items (user_id, item_id, quantity) VALUES (2, 140001, 200)")
        .execute(&db)
        .await
        .unwrap();

    let manager = SummonManager::new(2);
    let pool_v40 = 40141;
    let pick_v40 = 3066;
    manager
        .choose_enhanced_pool_hero(&db, pool_v40, pick_v40)
        .await
        .unwrap();

    // Unit-level check: first 6* is 100% the chosen hero across all RNG seeds; next 6* can lose 50/50.
    let cfg = config::get();
    let saved = summon::get_sp_pool_info(&db, 2, pool_v40)
        .await
        .unwrap()
        .unwrap();
    assert!(!saved.used_first_ssr_guarantee);
    let rules = GachaRules::from_pool(cfg.summon_pool.get(pool_v40).unwrap()).unwrap();
    let gacha_pool = build_gacha_pool(pool_v40, Some(&saved)).unwrap();
    let mut rng = StdRng::seed_from_u64(40141);
    let mut lost_second_fifty_fifty = false;
    for _ in 0..64 {
        let mut state = GachaState {
            pity_6: 69,
            up_guaranteed: false,
            first_ssr_guaranteed: true,
        };
        let first = state.single_pull(&rules, &gacha_pool, &mut rng, false);
        assert_eq!(first.hero_id, pick_v40);
        assert!(!state.first_ssr_guaranteed);
        assert!(!state.up_guaranteed);

        state.pity_6 = 69;
        let second = state.single_pull(&rules, &gacha_pool, &mut rng, false);
        if second.hero_id != pick_v40 {
            lost_second_fifty_fifty = true;
            assert!(state.up_guaranteed);
        }
    }
    assert!(lost_second_fifty_fifty);

    // End-to-end DB check: hitting hard pity on 40141 grants the selected hero and marks used_first_ssr_guarantee=true.
    summon::save_gacha_state(&db, 2, pool_v40, 69, false)
        .await
        .unwrap();
    let completion = manager.summon(&db, pool_v40, None, None, 1).await.unwrap();
    assert_eq!(completion.reply.summon_result[0].hero_id, Some(pick_v40));
    let after_v40 = summon::get_sp_pool_info(&db, 2, pool_v40)
        .await
        .unwrap()
        .unwrap();
    assert!(after_v40.used_first_ssr_guarantee);

    // A separate patch's Ripples on the Water pool (39112) still has its own fresh first-6* guarantee.
    let pool_v39 = 39112;
    let pick_v39 = 3121;
    manager
        .choose_enhanced_pool_hero(&db, pool_v39, pick_v39)
        .await
        .unwrap();
    summon::save_gacha_state(&db, 2, pool_v39, 69, false)
        .await
        .unwrap();
    let completion_v39 = manager.summon(&db, pool_v39, None, None, 1).await.unwrap();
    assert_eq!(
        completion_v39.reply.summon_result[0].hero_id,
        Some(pick_v39)
    );
    let after_v39 = summon::get_sp_pool_info(&db, 2, pool_v39)
        .await
        .unwrap()
        .unwrap();
    assert!(after_v39.used_first_ssr_guarantee);
}
