use super::*;
use crate::engine::fight::versions::FightVersion;
use crate::engine::{
    manager::{
        buff::{BuffCommand, BuffGrant},
        gauge::{GaugeCommand, GaugeOperation},
        hp::{HpCommand, HpKill},
    },
    mechanic::card::DealLimit,
    round::outcome::terminal_outcome_for_battle_id,
    runtime::schedule::start::{deal_round_start, settle_round_start},
};
use sonettobuf::effect_type_enum::EffectType;

const THRESHOLD_ORIGIN: CommandOrigin = CommandOrigin {
    domain: RuleDomain::BuffAct,
    key: DefinitionKey::new(1021, "BloodPoolCountAddExPoint"),
};

fn fight() -> Fight {
    let entity = |uid, team_type| FightEntityInfo {
        uid: Some(uid),
        team_type: Some(team_type),
        current_hp: Some(100),
        ex_point: Some(4),
        attr: Some(HeroAttribute {
            hp: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                ex_skill: Some(900),
                skill_group1: vec![100],
                ..entity(10, 1)
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![entity(20, 2)],
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn seed_threshold(managers: &mut BattleManagers, uid: i64, team: i32) -> i64 {
    managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin: THRESHOLD_ORIGIN,
            source_uid: uid,
            target_uid: uid,
            buff_id: 308802111,
            amount: Some(1),
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap();

    let key = crate::engine::mechanic::bloodtithe::rule::key(team);
    for operation in [
        GaugeOperation::Enable { max: Some(56) },
        GaugeOperation::ChangeValue { delta: 8 },
    ] {
        managers
            .execute_gauge(GaugeCommand::new(THRESHOLD_ORIGIN, key, operation))
            .unwrap();
    }

    managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .find(|feature| feature.owner_uid == uid && feature.buff_id == 308802111)
        .unwrap()
        .buff_uid
}

#[test]
fn bloodtithe_threshold_pays_after_normal_refill() {
    init_config();
    let fight = fight();
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    seed_threshold(&mut managers, 10, 1);
    let card = CardInfo {
        uid: Some(10),
        skill_id: Some(100),
        ..Default::default()
    };
    managers
        .execute_card(CardCommand::Setup(CardSetup {
            hand: Vec::new(),
            draw_pile: vec![card.clone()],
            deck_num: 1,
        }))
        .unwrap();

    let mut determinism = RoundDeterminism::default();
    let context = TargetContext {
        current_round: 3,
        ..Default::default()
    };
    let started = settle_round_start(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        context,
        &[],
    )
    .unwrap();
    assert_eq!(managers.ex_point.get(10), 4);

    let (_, next_round, _, dealt_cards) = deal_round_start(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        context,
        started,
        DealLimit {
            hand_size: 1,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(managers.ex_point.get(10), 5);
    assert_eq!(
        dealt_cards
            .iter()
            .filter_map(|card| card.skill_id)
            .collect::<Vec<_>>(),
        [100]
    );
    assert_eq!(managers.card.hand().len(), 1);
    assert_eq!(managers.card.hand()[0].skill_id, Some(100));

    let steps =
        crate::engine::packet::timeline::project_wire_fixture(&next_round.frames, FightVersion::V7)
            .unwrap();
    let [deal, payout, push, ..] = steps.as_slice() else {
        panic!("expected a deal, threshold payout and hand push");
    };
    assert_eq!(
        deal.act_effect[0].effect_type,
        Some(EffectType::Dealcard1 as i32)
    );
    let child = payout.act_effect[0].fight_step.as_ref().unwrap();
    assert_eq!(child.act_effect[0].buff_act_id, Some(1021));
    assert_eq!(
        child.act_effect[1].effect_type,
        Some(EffectType::Expointchange as i32)
    );
    assert_eq!(child.act_effect[1].effect_num, Some(1));
    assert_eq!(
        push.act_effect[0].effect_type,
        Some(EffectType::Cardspush as i32)
    );
}

#[test]
fn bloodtithe_threshold_keeps_only_winning_settlement_after_defeat() {
    init_config();
    let fight = fight();
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let losing_buff_uid = seed_threshold(&mut managers, 10, 1);
    seed_threshold(&mut managers, 20, 2);
    let mut determinism = RoundDeterminism::default();
    let context = TargetContext {
        current_round: 3,
        ..Default::default()
    };
    let started = settle_round_start(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        context,
        &[],
    )
    .unwrap();
    managers
        .execute_hp(HpCommand::Kill(HpKill {
            origin: CommandOrigin {
                domain: RuleDomain::Lifecycle,
                key: DefinitionKey::new(0, "TestDeath"),
            },
            source_uid: 20,
            target_uid: 10,
            config_effect: 1,
        }))
        .unwrap();
    let defeat = terminal_outcome_for_battle_id(context.battle_id, &pool, &managers).unwrap();
    assert_eq!(defeat.winning_team(), Some(2));
    assert!(managers.commit_terminal(defeat));

    let (settlement, next_round, _, _) = deal_round_start(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        context,
        started,
        DealLimit::default(),
    )
    .unwrap();

    assert_eq!(
        managers.gauge.preview_positive_threshold(
            crate::engine::mechanic::bloodtithe::rule::key(1),
            losing_buff_uid,
            1021,
            8,
            1,
        ),
        1
    );
    assert_eq!(managers.ex_point.get(10), 4);
    assert_eq!(managers.ex_point.get(20), 5);
    assert!(settlement.events.iter().any(|event| matches!(
        event,
        BattleEvent::ExPointChanged(change) if change.target_uid == 20
    )));
    assert!(
        !next_round
            .events
            .iter()
            .any(|event| matches!(event, BattleEvent::ExPointChanged(_)))
    );
}

#[test]
fn opening_bloodtithe_moxie_precedes_round_start_card_skill_in_same_step() {
    init_config();
    let fight = Fight {
        version: Some(7),
        progress: Some(0),
        progress_max: Some(100),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                model_id: Some(3088),
                current_hp: Some(100),
                ex_point: Some(0),
                passive_skill: vec![8300201],
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(20),
                team_type: Some(2),
                current_hp: Some(100),
                attr: Some(HeroAttribute {
                    hp: Some(100),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    seed_threshold(&mut managers, 10, 1);

    let (opening, _) = run_start(
        managers.catalog(),
        BattleAccess::new(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext {
                current_round: 1,
                ..Default::default()
            },
        ),
        CardSetup {
            hand: Vec::new(),
            draw_pile: Vec::new(),
            deck_num: 0,
        },
        0,
    )
    .unwrap();

    assert_eq!(managers.ex_point.get(10), 1);
    let mut synced = fight.clone();
    managers.fight_progress.sync_fight(&mut synced);
    assert_eq!(synced.progress, Some(8));
    let ex_event_pos = opening
        .events
        .iter()
        .position(|event| {
            matches!(
                event,
                BattleEvent::ExPointChanged(change) if change.target_uid == 10
            )
        })
        .expect("1021 ExPointChanged event in opening.events");
    let skills_card_event_pos = opening
        .events
        .iter()
        .rposition(|event| {
            matches!(
                event,
                BattleEvent::Kind(crate::engine::event::kind::EventKind::RoundStartCard)
            )
        })
        .expect("RoundStartCard event for skills lane in opening.events");
    assert!(
        ex_event_pos < skills_card_event_pos,
        "1021 ExPointChanged ({ex_event_pos}) must precede RoundStartCard skills event ({skills_card_event_pos})"
    );

    let steps =
        crate::engine::packet::timeline::project_wire_fixture(&opening.frames, FightVersion::V7)
            .unwrap();
    let shared_step = steps
        .iter()
        .find(|step| {
            let has_moxie = step.act_effect.iter().any(|effect| {
                effect
                    .fight_step
                    .as_ref()
                    .is_some_and(|child| child.act_id == Some(308802111))
            });
            let has_progress = step.act_effect.iter().any(|effect| {
                effect.fight_step.as_ref().is_some_and(|child| {
                    child.act_effect.iter().any(|nested| {
                        nested
                            .fight_step
                            .as_ref()
                            .is_some_and(|skill| skill.act_id == Some(8300201))
                    })
                })
            });
            has_moxie && has_progress
        })
        .expect("308802111 (1021) and 8300201 (742106) must share one opening EFFECT 0 step");

    let moxie_pos = shared_step
        .act_effect
        .iter()
        .position(|effect| {
            effect
                .fight_step
                .as_ref()
                .is_some_and(|child| child.act_id == Some(308802111))
        })
        .unwrap();
    let progress_pos = shared_step
        .act_effect
        .iter()
        .position(|effect| {
            effect.fight_step.as_ref().is_some_and(|child| {
                child.act_effect.iter().any(|nested| {
                    nested
                        .fight_step
                        .as_ref()
                        .is_some_and(|skill| skill.act_id == Some(8300201))
                })
            })
        })
        .unwrap();
    assert!(
        moxie_pos < progress_pos,
        "1021 BloodPoolCountAddExPoint must precede 742106 PerBloodPoolAddOrDec in opening EFFECT 0"
    );
}

#[test]
fn round_start_threshold_skill_runs_in_owner_order_before_later_slot_104() {
    init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    position: Some(1),
                    current_hp: Some(1_000),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(1_000),
                        attack: Some(100),
                        ..Default::default()
                    }),
                    passive_skill: vec![30950165],
                    buffs: vec![BuffInfo {
                        uid: Some(500),
                        buff_id: Some(30950113),
                        from_uid: Some(10),
                        duration: Some(3),
                        layer: Some(16),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                FightEntityInfo {
                    uid: Some(11),
                    team_type: Some(1),
                    position: Some(2),
                    current_hp: Some(1_000),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(1_000),
                        attack: Some(100),
                        ..Default::default()
                    }),
                    passive_skill: vec![30841431],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                team_type: Some(2),
                position: Some(1),
                current_hp: Some(1_000),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(1_000),
                    ..Default::default()
                }),
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };

    let mut managers = BattleManagers::seeded(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let mut determinism = RoundDeterminism::default();
    let context = TargetContext {
        current_round: 2,
        ..Default::default()
    };
    let started = settle_round_start(
        &mut managers,
        &pool,
        &catalog,
        &mut determinism,
        context,
        &[],
    )
    .unwrap();
    let steps = crate::engine::packet::timeline::project_wire_fixture(
        &started.steps.frames,
        FightVersion::V7,
    )
    .unwrap();

    fn collect_skill_ids(steps: &[sonettobuf::FightStep], out: &mut Vec<i32>) {
        for step in steps {
            if let Some(act_id) = step.act_id.filter(|&id| id > 0) {
                out.push(act_id);
            }
            for effect in &step.act_effect {
                if let Some(child) = effect.fight_step.as_ref() {
                    collect_skill_ids(std::slice::from_ref(child), out);
                }
            }
        }
    }

    let mut skill_ids = Vec::new();
    collect_skill_ids(&steps, &mut skill_ids);
    let threshold_pos = skill_ids
        .iter()
        .position(|&id| id == 30950165)
        .expect("slot-1 51104 passive 30950165 should fire");
    let late_pos = skill_ids
        .iter()
        .position(|&id| id == 30841431)
        .expect("slot-2 104 passive 30841431 should fire");
    assert!(
        threshold_pos < late_pos,
        "slot-1 51104 (30950165 at {threshold_pos}) must precede slot-2 104 (30841431 at {late_pos}): {skill_ids:?}"
    );
}
