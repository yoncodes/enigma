use super::*;

#[test]
fn lifetime_reward_bits_match_client_marker_layout() {
    let mark = (1..=9)
        .filter_map(lifetime_reward_bit)
        .fold(0, |mark, bit| mark | bit);
    assert_eq!(mark, 1022);
    assert_eq!(lifetime_reward_bit(-1), None);
    assert_eq!(lifetime_reward_bit(32), None);
}

#[test]
fn live_monday_capture_uses_first_sign_in_bonus() {
    assert_eq!(sign_in_bonus_id(1_784_590_847_043), 1);
}

#[tokio::test]
async fn sign_in_claims_active_month_card_and_daily_weekly_resets_clear_thumbnail_and_hero_story_week()
 {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query("INSERT INTO users (id, username, created_at, updated_at) VALUES (21, 'signin-month', 0, 0)")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO player_state (player_id, initial_login_complete, created_at, updated_at) VALUES (21, 1, 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    let far_future = (ServerTime::now_ms() / 1000) as i32 + 86_400 * 30;
    sqlx::query(
        "INSERT INTO user_month_card_history (user_id, card_id, start_time, end_time) VALUES (21, 610001, 0, ?)",
    )
    .bind(far_future)
    .execute(&pool)
    .await
    .unwrap();

    let outcome = SignInManager::new(21).sign_in(&pool).await.unwrap();
    assert!(!outcome.reply.sign_in_reward.is_empty());
    assert!(!outcome.reply.month_reward.is_empty());
    assert!(
        outcome
            .reply
            .month_reward
            .iter()
            .any(|m| m.materil_type == Some(2)
                && m.materil_id == Some(2)
                && m.quantity == Some(90))
    );

    // Second sign-in same day does not double-claim month card.
    let second = SignInManager::new(21).sign_in(&pool).await.unwrap();
    assert!(second.reply.month_reward.is_empty());

    // MarkMainThumbnail persists and resets on daily reset.
    let profile = crate::profile::ProfileManager::new(21);
    assert!(
        !database::db::player_state::get_main_thumbnail(&pool, 21)
            .await
            .unwrap()
    );
    profile.mark_main_thumbnail(&pool).await.unwrap();
    assert!(
        database::db::player_state::get_main_thumbnail(&pool, 21)
            .await
            .unwrap()
    );
    sign_in::reset_daily_counters(&pool, 21).await.unwrap();
    assert!(
        !database::db::player_state::get_main_thumbnail(&pool, 21)
            .await
            .unwrap()
    );

    // HeroStory week task reaches progress=1 at max weekly milestone, claims once, and resets weekly.
    let story = crate::story::StoryManager::new(21);
    assert_eq!(
        story.sync_week_task_progress(&pool).await.unwrap(),
        (0, false)
    );
    sqlx::query(
        "INSERT INTO user_task_activity (user_id, type_id, define_id, value, expiry_time, updated_at)
         VALUES (21, 2, 8, 27, 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    assert_eq!(
        story.sync_week_task_progress(&pool).await.unwrap(),
        (1, false)
    );
    let (_, rewards, _) = story.claim_week_task(&pool).await.unwrap();
    assert!(!rewards.currency_ids.is_empty());
    assert!(story.claim_week_task(&pool).await.is_err());
    sign_in::reset_weekly_counters(&pool, 21).await.unwrap();
    assert_eq!(
        database::db::game::stories::get_hero_story_week_state(&pool, 21)
            .await
            .unwrap(),
        (0, false)
    );
}
