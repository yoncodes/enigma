use super::*;
use flate2::read::GzDecoder;

fn runtime(mut fight: sonettobuf::Fight) -> ::battle::Battle {
    fight.version.get_or_insert(6);
    ::battle::tooling::unstarted_battle(
        ::battle::catalog::BattleCatalog::new(config::configs::get()),
        fight,
    )
    .unwrap()
}

#[test]
fn team_level_is_absent_when_no_entity_has_a_level() {
    let empty = sonettobuf::FightTeam::default();
    assert_eq!(average_team_level(&empty), None);

    let team = sonettobuf::FightTeam {
        entitys: vec![
            sonettobuf::FightEntityInfo {
                level: Some(10),
                ..Default::default()
            },
            sonettobuf::FightEntityInfo::default(),
            sonettobuf::FightEntityInfo {
                level: Some(20),
                ..Default::default()
            },
        ],
        ..Default::default()
    };
    assert_eq!(average_team_level(&team), Some(15));
}

#[test]
fn replay_record_keeps_cloth_and_card_operations_in_the_same_round() {
    let mut active = ActiveBattle::default();
    active.pending_cloth_skill_opers.push(UseClothSkillRequest {
        skill_id: Some(12),
        ..Default::default()
    });

    active.record_round(BeginRoundRequest {
        opers: vec![sonettobuf::BeginRoundOper::default()],
        ..Default::default()
    });

    let records = active.oper_records();
    assert_eq!(records.len(), 1);
    assert_eq!(records[0].cloth_skill_opers[0].skill_id, Some(12));
    assert_eq!(records[0].opers.len(), 1);
    assert!(active.pending_cloth_skill_opers.is_empty());
}

#[test]
fn replay_mode_is_projected_from_the_active_battle() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let active = ActiveBattle {
        is_replay: Some(true),
        runtime: runtime(sonettobuf::Fight {
            is_record: Some(false),
            ..Default::default()
        }),
        ..Default::default()
    };

    assert_eq!(active.start_reply().fight.unwrap().is_record, Some(true));
    assert_eq!(
        active.reconnect_reply().fight.unwrap().is_record,
        Some(true)
    );
}

#[tokio::test]
async fn replay_uses_the_saved_battle_seed() {
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    sqlx::query("CREATE TABLE dungeon_records (user_id INTEGER, episode_id INTEGER, seed TEXT)")
        .execute(&pool)
        .await
        .unwrap();
    sqlx::query("INSERT INTO dungeon_records VALUES (7, 60107, ?)")
        .bind(u64::MAX.to_string())
        .execute(&pool)
        .await
        .unwrap();

    assert_eq!(
        initial_battle_seed(&pool, 7, 60107, true).await.unwrap(),
        u64::MAX
    );
}

#[test]
fn begin_round_steps_use_the_clients_compressed_framing() {
    let reply = compress_round_steps(BeginRoundReply {
        round: Some(sonettobuf::FightRound {
            fight_step: vec![Default::default(), Default::default()],
            ..Default::default()
        }),
    })
    .unwrap();
    let round = reply.round.unwrap();

    assert_eq!(round.total_step, Some(2));
    assert!(round.fight_step.is_empty());

    let compressed = round.fight_step_bytes.unwrap();
    let mut decoder = GzDecoder::new(compressed.as_slice());
    let mut framed = Vec::new();
    decoder.read_to_end(&mut framed).unwrap();
    assert_eq!(framed, [0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 0]);
}

#[test]
fn active_fight_reconnects_from_its_committed_checkpoint() {
    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(async {
                    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
                    let _ = config::init(&data_dir);
                    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
                    database::run_migrations(&pool).await.unwrap();
                    sqlx::query(
                        "INSERT INTO users (id, username, created_at, updated_at)
                         VALUES (9, 'reconnect', 0, 0)",
                    )
                    .execute(&pool)
                    .await
                    .unwrap();
                    database::db::starter_data::load_all_starter_data(&pool, 9)
                        .await
                        .unwrap();

                    let mut active = ActiveBattle::prepare(
                        &pool,
                        9,
                        10002,
                        1002,
                        StartDungeonRequest {
                            chapter_id: Some(301),
                            episode_id: Some(10002),
                            fight_group: Some(sonettobuf::FightGroup {
                                cloth_id: Some(6),
                                ..Default::default()
                            }),
                            multiplication: Some(1),
                            ..Default::default()
                        },
                    )
                    .await
                    .unwrap();
                    let weekwalk_context = logic::weekwalk::WeekwalkBattleContext {
                        map_id: 10,
                        element_id: 20,
                        battle_id: 1002,
                    };
                    active.weekwalk_context = Some(weekwalk_context);
                    active
                        .activate(&pool, 9, &RewardSet::default())
                        .await
                        .unwrap();
                    let fight_id = active.fight_id.unwrap();
                    let mut state = BattleState::default();
                    state.restore_active(active);

                    let before = format!("{:?}", state.active_snapshot());
                    let checkpoint_before = battle::load_active_fight(&pool, 9)
                        .await
                        .unwrap()
                        .unwrap()
                        .checkpoint;
                    let mut rejected = state.active_snapshot().unwrap();
                    rejected.multiplication = Some(2);
                    rejected.fight_id = Some(fight_id + 1);
                    assert!(state.commit_active(&pool, 9, rejected).await.is_err());
                    assert_eq!(format!("{:?}", state.active_snapshot()), before);
                    assert_eq!(
                        battle::load_active_fight(&pool, 9)
                            .await
                            .unwrap()
                            .unwrap()
                            .checkpoint,
                        checkpoint_before
                    );

                    let mut candidate = state.active_snapshot().unwrap();
                    candidate
                        .use_cloth_skill(UseClothSkillRequest {
                            skill_id: Some(30010502),
                            from_id: Some(0),
                            r#type: Some(0),
                            ..Default::default()
                        })
                        .unwrap();
                    state.commit_active(&pool, 9, candidate).await.unwrap();

                    let mut candidate = state.active_snapshot().unwrap();
                    candidate.begin_round(BeginRoundRequest::default()).unwrap();
                    state.commit_active(&pool, 9, candidate).await.unwrap();

                    let mut candidate = state.active_snapshot().unwrap();
                    candidate.begin_round(BeginRoundRequest::default()).unwrap();
                    state.commit_active(&pool, 9, candidate).await.unwrap();

                    let active = state.active_snapshot().unwrap();
                    let expected = active.reconnect_reply();
                    let expected_start = active.start_reply();
                    let expected_cards = active.card_info_push();
                    let expected_reconnect_cards = active.reconnect_card_info_push();
                    let expected_records = active.oper_records();
                    let expected_round = expected.last_round.as_ref().unwrap();
                    assert!(expected_round.fight_step.is_empty());
                    assert!(expected_round.next_round_begin_step.is_empty());
                    assert!(expected_round.fight_step_bytes.is_none());
                    assert!(expected_round.before_cards1.is_empty());
                    assert!(expected_round.team_a_cards1.is_empty());
                    assert!(expected_reconnect_cards.deal_card_group.is_empty());
                    assert!(!expected_reconnect_cards.card_group.is_empty());
                    assert!(matches!(
                        BattleState::default().ensure_can_start(&pool, 9).await,
                        Err(AppError::InvalidRequest)
                    ));
                    assert!(
                        battle::create_fight_instance(
                            &pool,
                            battle::NewFightInstance {
                                user_id: 9,
                                episode_id: 10002,
                                battle_id: 1002,
                                multiplication: 1,
                                entry_cost: "{}",
                                checkpoint: "{}",
                                created_at: 0,
                            },
                        )
                        .await
                        .is_err()
                    );

                    let record = battle::load_active_fight(&pool, 9).await.unwrap().unwrap();
                    let restored = ActiveBattle::restore(&pool, 9, record).await.unwrap();

                    assert_eq!(restored.reconnect_reply(), expected);
                    assert_eq!(restored.start_reply(), expected_start);
                    assert_eq!(restored.card_info_push(), expected_cards);
                    assert_eq!(
                        restored.reconnect_card_info_push(),
                        expected_reconnect_cards
                    );
                    assert_eq!(restored.oper_records(), expected_records);
                    assert_eq!(restored.weekwalk_context, Some(weekwalk_context));
                    battle::finish_fight_instance(&pool, 9, fight_id)
                        .await
                        .unwrap();
                    assert!(battle::load_active_fight(&pool, 9).await.unwrap().is_none());
                    BattleState::default()
                        .ensure_can_start(&pool, 9)
                        .await
                        .unwrap();
                });
        })
        .unwrap()
        .join()
        .unwrap();
}

#[tokio::test]
async fn malformed_checkpoint_is_the_only_discardable_restore_error() {
    let legacy: BattleCheckpoint = serde_json::from_str(
        r#"{
            "chapter_id": 301,
            "start_request": {},
            "seed": 7,
            "tower_context": null,
            "act229_context": null
        }"#,
    )
    .unwrap();
    assert!(legacy.rounds.is_empty());
    assert!(legacy.pending_cloth_skill_opers.is_empty());

    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    let error = ActiveBattle::restore(
        &pool,
        9,
        database::db::game::battle::ActiveFightRecord {
            id: 1,
            episode_id: 10002,
            battle_id: 1002,
            multiplication: 1,
            entry_cost: "{}".into(),
            checkpoint: "{".into(),
        },
    )
    .await
    .unwrap_err();

    assert!(matches!(error, AppError::InvalidBattleCheckpoint(_)));
}

#[tokio::test]
async fn activation_rolls_back_cost_when_an_active_fight_already_exists() {
    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
    let _ = config::init(&data_dir);
    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
    database::run_migrations(&pool).await.unwrap();
    sqlx::query(
        "INSERT INTO users (id, username, created_at, updated_at)
         VALUES (9, 'activation', 0, 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO currencies (user_id, currency_id, quantity, last_recover_time)
         VALUES (9, 4, 5, ?)",
    )
    .bind(common::time::ServerTime::now_ms())
    .execute(&pool)
    .await
    .unwrap();
    let existing_fight = battle::create_fight_instance(
        &pool,
        battle::NewFightInstance {
            user_id: 9,
            episode_id: 10002,
            battle_id: 1002,
            multiplication: 1,
            entry_cost: "{}",
            checkpoint: "{}",
            created_at: 0,
        },
    )
    .await
    .unwrap();

    let mut active = ActiveBattle {
        chapter_id: 301,
        episode_id: 10002,
        battle_id: 1002,
        seed: 7,
        start_request: Some(StartDungeonRequest {
            chapter_id: Some(301),
            episode_id: Some(10002),
            fight_group: Some(Default::default()),
            ..Default::default()
        }),
        ..Default::default()
    };
    assert!(
        active
            .activate(&pool, 9, &reward::parse("2#4#3"))
            .await
            .is_err()
    );

    let quantity: i32 =
        sqlx::query_scalar("SELECT quantity FROM currencies WHERE user_id = 9 AND currency_id = 4")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(quantity, 5);
    assert!(active.fight_id.is_none());

    battle::finish_fight_instance(&pool, 9, existing_fight)
        .await
        .unwrap();
    active
        .activate(&pool, 9, &reward::parse("2#4#3"))
        .await
        .unwrap();
    let record = battle::load_active_fight(&pool, 9).await.unwrap().unwrap();
    let entry_cost: RewardSet = serde_json::from_str(&record.entry_cost).unwrap();
    assert_eq!(entry_cost.currencies, vec![(4, 3)]);
}

#[test]
fn mane_bulletin_reconnect_preserves_score_buffs_cards_and_start_of_round_state() {
    use crate::{
        handlers::dungeon::on_reconnect_fight,
        net::{
            app::AppState, context::ConnectionContext, outbound::CommandPacket,
            packet::ClientPacket,
        },
        player::{Player, PlayerState},
    };
    use sonettobuf::{
        BeginRoundOper, CardInfoPush, CmdId, ReconnectFightReply, ReconnectFightRequest,
    };
    use tokio::sync::mpsc;

    std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(|| {
            tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap()
                .block_on(async {
                    let data_dir = format!("{}/../data/excel2json", env!("CARGO_MANIFEST_DIR"));
                    let _ = config::init(&data_dir);
                    let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
                    database::run_migrations(&pool).await.unwrap();
                    let player_id = 19;
                    sqlx::query(
                        "INSERT INTO users (id, username, created_at, updated_at)
                         VALUES (?, 'mane-reconnect', 0, 0)",
                    )
                    .bind(player_id)
                    .execute(&pool)
                    .await
                    .unwrap();
                    database::db::starter_data::load_all_starter_data(&pool, player_id)
                        .await
                        .unwrap();
                    database::models::game::heros::UserHeroModel::new(player_id, pool.clone())
                        .create_hero(3023)
                        .await
                        .unwrap();
                    let hero_uid: i64 = sqlx::query_scalar(
                        "SELECT uid FROM heroes WHERE user_id = ? ORDER BY uid LIMIT 1",
                    )
                    .bind(player_id)
                    .fetch_one(&pool)
                    .await
                    .unwrap();
                    sqlx::query("UPDATE heroes SET level = 60, rank = 4 WHERE uid = ?")
                        .bind(hero_uid)
                        .execute(&pool)
                        .await
                        .unwrap();

                    let episode = config::configs::get().episode.get(13_500_420).unwrap();
                    let mut active = ActiveBattle::prepare(
                        &pool,
                        player_id,
                        episode.id,
                        episode.battle_id,
                        StartDungeonRequest {
                            chapter_id: Some(episode.chapter_id),
                            episode_id: Some(episode.id),
                            fight_group: Some(sonettobuf::FightGroup {
                                hero_list: vec![hero_uid],
                                cloth_id: Some(1),
                                ..Default::default()
                            }),
                            multiplication: Some(1),
                            ..Default::default()
                        },
                    )
                    .await
                    .unwrap();
                    active
                        .activate(&pool, player_id, &RewardSet::default())
                        .await
                        .unwrap();

                    let mut state = BattleState::default();
                    state.restore_active(active);

                    let boss_uid = state
                        .active_snapshot()
                        .unwrap()
                        .reconnect_reply()
                        .fight
                        .unwrap()
                        .defender
                        .unwrap()
                        .entitys
                        .iter()
                        .find(|entity| entity.model_id == Some(118_353_111))
                        .and_then(|entity| entity.uid)
                        .unwrap();
                    let opening_cards = state.active_snapshot().unwrap().reconnect_card_info_push();
                    let play_index = opening_cards
                        .card_group
                        .iter()
                        .position(|card| card.skill_id == Some(30_230_111))
                        .unwrap() as i32
                        + 1;
                    let mut candidate = state.active_snapshot().unwrap();
                    candidate
                        .begin_round(BeginRoundRequest {
                            opers: vec![BeginRoundOper {
                                oper_type: Some(1),
                                param1: Some(play_index),
                                to_id: Some(boss_uid),
                                ..Default::default()
                            }],
                            ..Default::default()
                        })
                        .unwrap();
                    state
                        .commit_active(&pool, player_id, candidate)
                        .await
                        .unwrap();

                    let before = state.active_snapshot().unwrap();
                    let expected_score = before.runtime.activity_score();
                    assert!(
                        expected_score > 0,
                        "expected Mane's Bulletin damage score after round 1"
                    );
                    let expected_cards = before.reconnect_card_info_push();
                    assert!(!expected_cards.card_group.is_empty());
                    assert!(expected_cards.deal_card_group.is_empty());

                    let app = Box::leak(Box::new(AppState::new(pool, config::configs::get())));
                    let (outbound, mut packets) = mpsc::channel(8);
                    let mut ctx = ConnectionContext::new(outbound, app);
                    ctx.player = Some(Player::new(player_id, PlayerState::new(player_id, 0)));

                    on_reconnect_fight(
                        &mut ctx,
                        ClientPacket {
                            sequence: 1,
                            cmd_id: CmdId::ReconnectFightCmd as i16,
                            up_tag: 5,
                            data: ReconnectFightRequest::default().encode_to_vec(),
                        },
                    )
                    .await
                    .unwrap();

                    let reply = match packets.recv().await.unwrap() {
                        CommandPacket::Reply { cmd_id, body, .. } => {
                            assert_eq!(cmd_id, CmdId::ReconnectFightCmd);
                            ReconnectFightReply::decode(body.as_slice()).unwrap()
                        }
                        CommandPacket::Push { .. } => panic!("expected ReconnectFightReply"),
                    };
                    let cards = match packets.recv().await.unwrap() {
                        CommandPacket::Push { cmd_id, body, .. } => {
                            assert_eq!(cmd_id, CmdId::CardInfoPushCmd);
                            CardInfoPush::decode(body.as_slice()).unwrap()
                        }
                        CommandPacket::Reply { .. } => panic!("expected CardInfoPush"),
                    };

                    let fight = reply.fight.as_ref().unwrap();
                    assert_eq!(fight.cur_round, Some(2));
                    let attacker = fight.attacker.as_ref().unwrap();
                    let score_indicator = attacker
                        .indicators
                        .iter()
                        .find(|indicator| indicator.inticator_id == Some(4))
                        .and_then(|indicator| indicator.num);
                    assert_eq!(score_indicator, Some(expected_score));
                    let defender = fight.defender.as_ref().unwrap();
                    let boss = defender
                        .entitys
                        .iter()
                        .find(|entity| entity.uid == Some(boss_uid))
                        .unwrap();
                    assert_eq!(
                        boss.current_hp,
                        before
                            .runtime
                            .entity_info(boss_uid)
                            .and_then(|entity| entity.current_hp)
                    );
                    assert_eq!(
                        boss.buffs,
                        before
                            .runtime
                            .entity_info(boss_uid)
                            .map(|entity| entity.buffs)
                            .unwrap_or_default()
                    );

                    let round = reply.last_round.as_ref().unwrap();
                    assert_eq!(round.cur_round, Some(2));
                    assert!(round.fight_step.is_empty());
                    assert!(round.next_round_begin_step.is_empty());
                    assert!(round.fight_step_bytes.is_none());
                    assert!(round.before_cards1.is_empty());
                    assert!(round.team_a_cards1.is_empty());
                    assert!(!round.ai_use_cards.is_empty());
                    assert_eq!(cards, expected_cards);
                });
        })
        .unwrap()
        .join()
        .unwrap();
}
