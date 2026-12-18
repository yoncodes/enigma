use super::ops::CollegeManager;
use super::state::{
    BUILDING_ASHMERE, BUILDING_COMMONS, BUILDING_LIGHTDRAW, BUILDING_REFLECTUARY,
    BUILDING_VERNAL_HOUSE, INITIAL_STAGE_ID, ITEM_AP, ITEM_LOOKING_GLASS, ITEM_OBSERVER_EYE,
    ITEM_SILVER_SPROUT, ITEM_SLEEPLESS_LAMP,
};
use crate::error::AppError;
use sqlx::SqlitePool;

async fn test_db() -> SqlitePool {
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
         VALUES (1, 'college-test', 0, 0)",
    )
    .execute(&db)
    .await
    .unwrap();
    db
}

#[tokio::test]
async fn college_lifecycle_buildings_slots_rounds_recruit_refine_events_milestones() {
    let db = test_db().await;
    let mgr = CollegeManager::new(1);

    let scene = mgr.scene_info(&db).await.unwrap().scene.unwrap();
    assert_eq!(scene.prop.as_ref().unwrap().stage, Some(INITIAL_STAGE_ID));
    assert_eq!(scene.prop.as_ref().unwrap().round, Some(1));
    assert_eq!(scene.character_box.as_ref().unwrap().characters.len(), 3);
    assert_eq!(scene.task_box.as_ref().unwrap().tasks.len(), 2);

    // Upgrade Reflectuary (cost 4002001:100, player starts with 100 Looking-Glass & 6 AP).
    let up = mgr
        .building_upgrade(&db, BUILDING_REFLECTUARY)
        .await
        .unwrap();
    let reflectuary = up.push.pushs[0]
        .building
        .iter()
        .find(|b| b.id == Some(BUILDING_REFLECTUARY))
        .unwrap();
    assert_eq!(reflectuary.level, Some(1));

    // Assign companion UID 1 to Reflectuary and advance a round.
    mgr.building_slot_oper(&db, BUILDING_REFLECTUARY, vec![1])
        .await
        .unwrap();
    let round_res = mgr.end_round(&db).await.unwrap();
    let scene_r2 = round_res.push.pushs[0].scene.as_ref().unwrap();
    assert_eq!(scene_r2.prop.as_ref().unwrap().round, Some(2));
    let ap_count = scene_r2
        .bag
        .as_ref()
        .unwrap()
        .items
        .iter()
        .find(|i| i.id == Some(ITEM_AP))
        .and_then(|i| i.count);
    assert_eq!(ap_count, Some(5));
    let lg_count = scene_r2
        .bag
        .as_ref()
        .unwrap()
        .items
        .iter()
        .find(|i| i.id == Some(ITEM_LOOKING_GLASS))
        .and_then(|i| i.count)
        .unwrap();
    assert!(lg_count >= 160);

    // Trigger event round (round 3) & world map exploration after assigning to area 4011001.
    mgr.world_map_slot_oper(&db, 4011001, vec![2])
        .await
        .unwrap();
    let round_r3 = mgr.end_round(&db).await.unwrap();
    let ev_ids = &round_res.push.pushs[0].event_box.as_ref().unwrap().event_id;
    assert!(ev_ids.is_empty());
    let ev_id = round_r3.push.pushs[0].event_box.as_ref().unwrap().event_id[0];
    let after_ev = mgr.event_option(&db, ev_id, 0).await.unwrap();
    assert!(
        after_ev.push.pushs[0]
            .event_box
            .as_ref()
            .unwrap()
            .event_id
            .is_empty()
    );

    // Grant resources in bag to test upgrade, Commons recruitment, Ashmere refining, and dismiss.
    let mut state: super::state::CollegeState = serde_json::from_str(
        &database::db::game::college::get_state_json(&db, 1)
            .await
            .unwrap()
            .unwrap(),
    )
    .unwrap();
    state.add_bag_items(&[
        (ITEM_LOOKING_GLASS, 30_000),
        (ITEM_SILVER_SPROUT, 2_000),
        (ITEM_OBSERVER_EYE, 20),
    ]);
    state.add_bag_items(&[(ITEM_SLEEPLESS_LAMP, 10_000)]);
    database::db::game::college::save_state_json(&db, 1, &serde_json::to_string(&state).unwrap())
        .await
        .unwrap();

    // Upgrade Commons (Lv1), recruit 1 candidate, and confirm recruitment.
    mgr.building_upgrade(&db, BUILDING_COMMONS).await.unwrap();
    let rec = mgr.building_recruitment(&db).await.unwrap();
    let commons = rec.push.pushs[0]
        .building
        .iter()
        .find(|b| b.id == Some(BUILDING_COMMONS))
        .unwrap();
    assert_eq!(
        commons.recruitment_prop.as_ref().unwrap().characters.len(),
        1
    );
    let rec_conf = mgr
        .building_recruitment_confirm(&db, 1, Some(0))
        .await
        .unwrap();
    let chars = &rec_conf.push.pushs[0].character;
    assert!(chars.len() >= 4);
    let new_uid = chars.last().unwrap().uid.unwrap();

    // Upgrade companion, then dismiss if NPC or test refining on Ashmere Hall.
    let up_char = mgr.character_upgrade(&db, 1).await.unwrap();
    let uid1 = up_char.push.pushs[0]
        .character
        .iter()
        .find(|c| c.uid == Some(1))
        .unwrap();
    assert_eq!(uid1.level, Some(2));
    assert_eq!(uid1.entries.len(), 2);

    // Upgrade Lightdraw + Vernal House + Ashmere Hall so Ashmere (Lv2) allows locking 1 entry.
    mgr.building_upgrade(&db, BUILDING_LIGHTDRAW).await.unwrap();
    mgr.building_upgrade(&db, BUILDING_VERNAL_HOUSE)
        .await
        .unwrap();
    mgr.building_upgrade(&db, BUILDING_ASHMERE).await.unwrap();
    mgr.building_upgrade(&db, BUILDING_ASHMERE).await.unwrap();
    mgr.building_lock_entry(&db, 1, 0, true).await.unwrap();
    mgr.building_refined(&db, 1).await.unwrap();
    mgr.building_confirm_entry(&db, 1).await.unwrap();

    // Dismissing starter unique (empty dismissReward) rejects, whereas NPC/4022001 succeeds.
    assert!(matches!(
        mgr.character_dismiss(&db, 1).await,
        Err(AppError::InvalidRequest)
    ));
    if chars.iter().any(|c| {
        c.uid == Some(new_uid)
            && config::configs::get()
                .college_actor_growth
                .iter()
                .any(|g| g.id == c.id.unwrap() && !g.dismiss_reward.is_empty())
    }) {
        mgr.character_dismiss(&db, new_uid).await.unwrap();
    }

    // Activate two story nodes (pts=3 + pts=3 = 6) to claim college_reward #4033001 (score=6 -> 40002011).
    mgr.milestone_active_node(&db, 4061001).await.unwrap();
    mgr.milestone_active_node(&db, 4061002).await.unwrap();
    mgr.milestone_read_state(&db, 4061001).await.unwrap();
    let claim = mgr.milestone_claim(&db).await.unwrap();
    assert!(!claim.material_changes.is_empty());
}
