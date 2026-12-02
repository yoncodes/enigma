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
