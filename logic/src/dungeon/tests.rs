use super::*;

async fn test_pool(user_id: i64) -> SqlitePool {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query("INSERT INTO users (id, username, created_at, updated_at) VALUES (?, ?, 0, 0)")
        .bind(user_id)
        .bind(format!("dungeon-{user_id}"))
        .execute(&pool)
        .await
        .unwrap();
    pool
}

#[tokio::test]
async fn map_element_completion_persists_record_without_replaying_rewards() {
    let pool = test_pool(31).await;
    let element = config::configs::get()
        .chapter_map_element
        .iter()
        .find(|element| element.reward.is_empty() && element.reward_point == 0)
        .unwrap();
    sqlx::query(
        "INSERT INTO user_dungeon_elements (user_id, element_id, is_finished)
         VALUES (31, ?, 0)",
    )
    .bind(element.id)
    .execute(&pool)
    .await
    .unwrap();

    let manager = DungeonManager::new(31);
    let completion = manager
        .complete_map_element(&pool, element.id, vec![1, 2], "choice=2".into())
        .await
        .unwrap();
    assert_eq!(completion.reply.element_id, Some(element.id));
    assert_eq!(
        manager
            .map_element_records(&pool, vec![element.id])
            .await
            .unwrap()
            .record_infos[0]
            .record
            .as_deref(),
        Some("choice=2")
    );
    assert!(
        manager
            .complete_map_element(&pool, element.id, Vec::new(), String::new())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn finished_map_element_unlocks_its_configured_dependent() {
    let pool = test_pool(32).await;
    let (element, prerequisite) = config::configs::get()
        .chapter_map_element
        .iter()
        .find_map(|element| {
            element
                .condition
                .strip_prefix("ChapterMapElement=")
                .and_then(|id| id.parse::<i32>().ok())
                .map(|id| (element, id))
        })
        .unwrap();
    sqlx::query("INSERT INTO user_dungeon_maps (user_id, map_id) VALUES (32, ?)")
        .bind(element.map_id)
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO user_dungeon_elements (user_id, element_id, is_finished)
         VALUES (32, ?, 1)",
    )
    .bind(prerequisite)
    .execute(&pool)
    .await
    .unwrap();

    let (_, unlocked) = dungeons::reconcile_map_progression(&pool, 32)
        .await
        .unwrap();
    assert!(unlocked.contains(&element.id));
}

#[tokio::test]
async fn completed_episode_unlocks_maps_that_reference_its_chain_alias() {
    let pool = test_pool(34).await;
    sqlx::query("INSERT INTO user_dungeon_maps (user_id, map_id) VALUES (34, 10404)")
        .execute(&pool)
        .await
        .unwrap();

    for (chapter_id, episode_id, expected_map_id) in [(104, 10404, 10405), (105, 10502, 10503)] {
        sqlx::query(
            "INSERT INTO user_dungeons
                (user_id, chapter_id, episode_id, star, created_at, updated_at)
             VALUES (34, ?, ?, 1, 0, 0)",
        )
        .bind(chapter_id)
        .bind(episode_id)
        .execute(&pool)
        .await
        .unwrap();

        let (maps, elements) = dungeons::reconcile_map_progression(&pool, 34)
            .await
            .unwrap();
        assert!(maps.contains(&expected_map_id));
        if episode_id == 10404 {
            assert!(elements.contains(&1040401));
        }
    }
}

#[tokio::test]
async fn anchorless_chapter_map_opens_after_its_predecessor_chapter() {
    let pool = test_pool(35).await;
    let game_data = config::configs::get();
    let map = game_data.chapter_map.get(31101).unwrap();
    let chapter = game_data.chapter.get(map.chapter_id).unwrap();
    let first_element = game_data.chapter_map_element.get(311101).unwrap();
    let root_map = game_data.chapter_map.get(1110101).unwrap();
    let root_chapter = game_data.chapter.get(root_map.chapter_id).unwrap();
    let other_gated_map = game_data.chapter_map.get(31001).unwrap();
    let other_gated_chapter = game_data.chapter.get(other_gated_map.chapter_id).unwrap();

    assert!(map.unlock_condition.is_empty());
    assert_eq!(chapter.episode_id, 0);
    assert!(chapter.pre_chapter > 0);
    assert_eq!(first_element.map_id, map.id);
    assert!(first_element.condition.is_empty());
    assert!(root_map.unlock_condition.is_empty());
    assert_eq!(root_chapter.episode_id, 0);
    assert_eq!(root_chapter.pre_chapter, 0);
    assert_eq!(other_gated_chapter.episode_id, 0);
    assert!(other_gated_chapter.pre_chapter > 0);

    let (maps, elements) = dungeons::reconcile_map_progression(&pool, 35)
        .await
        .unwrap();

    assert!(!maps.contains(&map.id));
    assert!(!maps.contains(&other_gated_map.id));
    assert!(!elements.contains(&first_element.id));
    assert!(maps.contains(&root_map.id));

    let predecessor = game_data
        .episode
        .iter()
        .rfind(|episode| episode.chapter_id == chapter.pre_chapter)
        .unwrap();
    let predecessor_before_terminal = game_data
        .episode
        .iter()
        .rev()
        .filter(|episode| episode.chapter_id == chapter.pre_chapter)
        .nth(1)
        .unwrap();
    let other_predecessor = game_data
        .episode
        .iter()
        .rfind(|episode| episode.chapter_id == other_gated_chapter.pre_chapter)
        .unwrap();
    let other_before_terminal = game_data
        .episode
        .iter()
        .rev()
        .filter(|episode| episode.chapter_id == other_gated_chapter.pre_chapter)
        .nth(1)
        .unwrap();

    for episode in [predecessor_before_terminal, other_before_terminal] {
        sqlx::query(
            "INSERT INTO user_dungeons
                (user_id, chapter_id, episode_id, star, created_at, updated_at)
             VALUES (35, ?, ?, 1, 0, 0)",
        )
        .bind(episode.chapter_id)
        .bind(episode.id)
        .execute(&pool)
        .await
        .unwrap();
    }

    let (maps, _) = dungeons::reconcile_map_progression(&pool, 35)
        .await
        .unwrap();
    assert!(!maps.contains(&map.id));
    assert!(!maps.contains(&other_gated_map.id));

    sqlx::query(
        "INSERT INTO user_dungeons
            (user_id, chapter_id, episode_id, star, created_at, updated_at)
         VALUES (35, ?, ?, 1, 0, 0)",
    )
    .bind(predecessor.chapter_id)
    .bind(predecessor.id)
    .execute(&pool)
    .await
    .unwrap();

    let (maps, elements) = dungeons::reconcile_map_progression(&pool, 35)
        .await
        .unwrap();

    assert!(maps.contains(&map.id));
    assert!(!maps.contains(&other_gated_map.id));
    assert!(elements.contains(&first_element.id));
    assert!(!elements.contains(&311102));

    sqlx::query(
        "INSERT INTO user_dungeons
            (user_id, chapter_id, episode_id, star, created_at, updated_at)
         VALUES (35, ?, ?, 1, 0, 0)",
    )
    .bind(other_predecessor.chapter_id)
    .bind(other_predecessor.id)
    .execute(&pool)
    .await
    .unwrap();

    let (maps, _) = dungeons::reconcile_map_progression(&pool, 35)
        .await
        .unwrap();
    assert!(maps.contains(&other_gated_map.id));

    sqlx::query(
        "UPDATE user_dungeon_elements SET is_finished = 1
         WHERE user_id = 35 AND element_id = ?",
    )
    .bind(first_element.id)
    .execute(&pool)
    .await
    .unwrap();

    let (_, elements) = dungeons::reconcile_map_progression(&pool, 35)
        .await
        .unwrap();

    assert!(elements.contains(&311102));
}

#[tokio::test]
async fn chapter_unlock_grants_reward_character_once() {
    let pool = test_pool(33).await;
    let manager = DungeonManager::new(33);
    let first = manager.unlock_chapter(&pool, 113).await.unwrap();

    assert!(first.trails.rewards.hero_ids.contains(&3154));
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM heroes WHERE user_id = 33 AND hero_id = 3154",
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        1
    );
    assert_eq!(
        sqlx::query_scalar::<_, i32>(
            "SELECT duplicate_count FROM heroes WHERE user_id = 33 AND hero_id = 3154",
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        0
    );

    let repeated = manager.unlock_chapter(&pool, 113).await.unwrap();

    assert!(repeated.trails.rewards.hero_ids.is_empty());
    assert_eq!(
        sqlx::query_scalar::<_, i64>(
            "SELECT COUNT(*) FROM heroes WHERE user_id = 33 AND hero_id = 3154",
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        1
    );
    assert_eq!(
        sqlx::query_scalar::<_, i32>(
            "SELECT duplicate_count FROM heroes WHERE user_id = 33 AND hero_id = 3154",
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        0
    );
}

#[tokio::test]
async fn stage_unlock_completes_its_story_and_hard_family_once() {
    let pool = test_pool(36).await;
    let manager = DungeonManager::new(36);
    let first = manager.unlock_stage(&pool, 10303).await.unwrap();

    for episode_id in [10303, 20301] {
        let episode = config::configs::get().episode.get(episode_id).unwrap();
        let expected = completion_rewards(episode, true, 0, configured_clear_star(episode), 1);
        let completed = first
            .episodes
            .iter()
            .find(|completion| {
                completion
                    .dungeon
                    .as_ref()
                    .is_some_and(|dungeon| dungeon.episode_id == episode_id)
            })
            .unwrap();

        assert!(
            expected
                .first_bonus
                .iter()
                .all(|reward| completed.material_changes.contains(reward))
        );
        assert_eq!(
            dungeons::episode_star(&pool, 36, episode_id).await.unwrap(),
            configured_clear_star(episode)
        );
    }
    assert!(
        first
            .episodes
            .iter()
            .any(|completion| completion.finished_story_ids.contains(&100303))
    );

    let repeated = manager.unlock_stage(&pool, 10303).await.unwrap();
    assert!(!repeated.changed);
    assert!(repeated.episodes.is_empty());
}

#[test]
fn final_initial_tutorial_battle_grants_room_inventory_outside_bonus_lists() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let tables = config::configs::get();
    let episode = tables
        .episode
        .get(tables.initial_tutorial_final_episode().unwrap())
        .unwrap();

    let completion = completion_rewards(episode, true, 0, 2, 1);

    assert_eq!(completion.rewards.block_packages, [(6, 1)]);
    assert_eq!(completion.rewards.room_buildings, [(22201, 1)]);
    assert!(completion.first_bonus.is_empty());
    assert!(completion.normal_bonus.is_empty());
    assert!(completion.advanced_bonus.is_empty());
}

#[test]
fn breakthrough_repeat_clear_grants_configured_normal_rewards() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let episode = config::configs::get().episode.get(70104).unwrap();

    let completion = completion_rewards(episode, false, 2, 2, 1);

    assert_eq!(completion.player_exp, 0);
    assert!(completion.first_bonus.is_empty());
    assert!(completion.normal_bonus.contains(&(1, 115012, 2)));
    assert!(completion.normal_bonus.contains(&(2, 3, 240)));
    assert!(completion.normal_bonus.contains(&(3, 0, 240)));

    let four_runs = completion_rewards(episode, false, 2, 2, 4);
    assert!(four_runs.normal_bonus.contains(&(1, 115012, 8)));
}

#[test]
fn pneuma_analysis_splits_free_and_paid_runs_with_thoughts_and_psychubes() {
    use rand::{SeedableRng, rngs::StdRng};

    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let episode = config::configs::get().episode.get(60107).unwrap();

    let mut rng = StdRng::seed_from_u64(42);
    let mixed = completion_rewards_with_rng(episode, false, 2, 2, 2, 2, &mut rng);
    assert!(mixed.normal_bonus.contains(&(2, 21, 14)));
    assert!(mixed.normal_bonus.contains(&(2, 20, 18)));
    assert!(mixed.normal_bonus.contains(&(9, 1003, 8)));
    assert!(mixed.normal_bonus.contains(&(9, 1002, 10)));
    assert!(mixed.normal_bonus.contains(&(3, 0, 500)));
    assert!(mixed.normal_bonus.contains(&(2, 3, 500)));
    let five_star_count: i32 = mixed
        .normal_bonus
        .iter()
        .filter(|(ty, id, _)| *ty == 9 && (1306..=1310).contains(id))
        .map(|(_, _, qty)| *qty)
        .sum();
    let four_star_count: i32 = mixed
        .normal_bonus
        .iter()
        .filter(|(ty, id, _)| *ty == 9 && (1201..=1206).contains(id))
        .map(|(_, _, qty)| *qty)
        .sum();
    assert_eq!(five_star_count, 2);
    assert_eq!(four_star_count, 8);

    let paid = completion_rewards_with_rng(episode, false, 2, 2, 0, 4, &mut rng);
    assert!(paid.normal_bonus.contains(&(2, 21, 8)));
    assert!(
        !paid
            .normal_bonus
            .iter()
            .any(|(ty, id, _)| *ty == 2 && *id == 20)
    );
    assert!(paid.normal_bonus.contains(&(9, 1003, 4)));
    assert!(paid.normal_bonus.contains(&(9, 1002, 12)));
    assert!(paid.normal_bonus.contains(&(3, 0, 1000)));
    assert!(paid.normal_bonus.contains(&(2, 3, 1000)));
    let paid_five_star: i32 = paid
        .normal_bonus
        .iter()
        .filter(|(ty, id, _)| *ty == 9 && (1306..=1310).contains(id))
        .map(|(_, _, qty)| *qty)
        .sum();
    let paid_four_star: i32 = paid
        .normal_bonus
        .iter()
        .filter(|(ty, id, _)| *ty == 9 && (1201..=1206).contains(id))
        .map(|(_, _, qty)| *qty)
        .sum();
    assert_eq!(paid_five_star, 0);
    assert_eq!(paid_four_star, 12);
}

#[test]
fn hard_reward_tables_roll_weight_and_random_groups_per_run() {
    use rand::{SeedableRng, rngs::StdRng};

    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let episode = config::configs::get().episode.get(21002).unwrap();

    let mut rng = StdRng::seed_from_u64(7);
    let mut main_110603 = 0;
    let mut main_110201 = 0;
    let mut random_110602 = 0;
    for _ in 0..25 {
        let res = completion_rewards_with_rng(episode, false, 2, 2, 0, 4, &mut rng);
        assert!(res.normal_bonus.contains(&(3, 0, 800)));
        for &(ty, id, qty) in &res.normal_bonus {
            if ty == 1 && id == 110603 {
                main_110603 += qty;
            } else if ty == 1 && id == 110201 {
                main_110201 += qty;
            } else if ty == 1 && id == 110602 {
                random_110602 += qty;
            }
        }
    }
    assert_eq!(main_110603 + main_110201, 100);
    assert!(main_110603 > 0);
    assert!(main_110201 > 0);
    assert!(random_110602 > 0);
}

#[test]
fn legacy_empty_fix_bonus_stages_roll_reward_list_drops() {
    use rand::{SeedableRng, rngs::StdRng};

    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let hard = config::configs::get().episode.get(20411).unwrap();
    let building = config::configs::get().episode.get(100104).unwrap();

    let mut rng = StdRng::seed_from_u64(99);
    let mut hard_items = 0;
    for _ in 0..20 {
        let res = completion_rewards_with_rng(hard, false, 2, 2, 0, 1, &mut rng);
        assert!(res.normal_bonus.contains(&(3, 0, 180)));
        hard_items += res
            .normal_bonus
            .iter()
            .filter(|(ty, _, _)| *ty == 1)
            .map(|(_, _, qty)| *qty)
            .sum::<i32>();
    }
    assert!(hard_items > 0);

    let bld = completion_rewards_with_rng(building, false, 2, 2, 0, 1, &mut rng);
    assert!(bld.normal_bonus.contains(&(1, 190007, 12)));
}

#[test]
fn configured_normal_reward_tables_pay_on_every_clear() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    for (episode_id, currency, amount, exp) in [
        (3810113, 3801, 120, 120),
        (3830113, 3801, 170, 150),
        (3840113, 3801, 250, 200),
    ] {
        let episode = config::configs::get().episode.get(episode_id).unwrap();
        let first = completion_rewards(episode, true, 0, 2, 1);
        let repeated = completion_rewards(episode, false, 2, 2, 1);
        assert!(repeated.normal_bonus.contains(&(2, currency, amount)));
        assert!(repeated.normal_bonus.contains(&(2, 3, exp)));
        assert!(repeated.normal_bonus.contains(&(3, 0, exp)));
        assert_eq!(first.normal_bonus, repeated.normal_bonus);
        assert!(repeated.first_bonus.is_empty());
        assert!(repeated.advanced_bonus.is_empty());
        let multiplied = completion_rewards(episode, false, 2, 2, 2);
        assert!(multiplied.normal_bonus.contains(&(2, currency, amount * 2)));
    }
}

#[test]
fn permanent_clears_use_their_guaranteed_reward_source() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    for episode_id in [2110101, 1310106] {
        let episode = config::configs::get().episode.get(episode_id).unwrap();
        let completion = completion_rewards(episode, false, 2, 2, 1);
        assert_eq!(completion.rewards.player_exp, 120);
        assert_eq!(completion.rewards.currencies, vec![(3, 120)]);
    }
    assert!(reward::parse_fixed_reward(2130202, 25).is_empty());
}

#[test]
fn configured_clear_star_matches_battle_star_for_empty_advanced_conditions() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let episodes = &config::configs::get().episode;
    assert_eq!(configured_clear_star(episodes.get(10102).unwrap()), 1);
    assert_eq!(configured_clear_star(episodes.get(10001).unwrap()), 2);
    assert_eq!(configured_clear_star(episodes.get(40106).unwrap()), 2);
    assert_eq!(configured_clear_star(episodes.get(60107).unwrap()), 2);
    assert_eq!(configured_clear_star(episodes.get(70406).unwrap()), 2);
    assert_eq!(configured_clear_star(episodes.get(10101).unwrap()), 2);
}
