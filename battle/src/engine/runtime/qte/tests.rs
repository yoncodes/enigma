use sonettobuf::{Fight, FightEntityInfo, FightTeam, HeroAttribute, effect_type_enum::EffectType};

use crate::engine::{
    entity::{builder::EntityBuilder, input::HeroBuildInput},
    fight::versions::FightWireSchema,
    manager::{
        buff::{BuffCommand, BuffGrant},
        ex_point::{ExPointCommand, ExPointSet},
        qte::QteCommand,
    },
    runtime::{BattleRuntime, RuntimeOptions},
    skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
};

fn build_hero(
    uid: i64,
    hero_id: i32,
    ex_skill_level: i32,
    destiny_stone: i32,
    pos: i32,
) -> FightEntityInfo {
    crate::test_support::init_config();
    let mut hero = EntityBuilder::new(
        HeroBuildInput {
            uid,
            hero_id,
            rank: 4,
            level: 180,
            ex_skill_level,
            destiny_stone,
            destiny_rank: if destiny_stone > 0 { 4 } else { 0 },
            ..Default::default()
        },
        pos,
        1,
    )
    .build()
    .unwrap();
    if let Some(attr) = hero.attr.as_mut() {
        attr.hp = Some(100_000);
        attr.attack = Some(2_000);
    }
    hero.current_hp = Some(100_000);
    hero
}

fn dummy_defender(uid: i64, hp: i32) -> FightEntityInfo {
    FightEntityInfo {
        uid: Some(uid),
        model_id: Some(10001),
        team_type: Some(2),
        position: Some(1),
        entity_type: Some(2),
        current_hp: Some(hp),
        attr: Some(HeroAttribute {
            hp: Some(hp),
            attack: Some(100),
            defense: Some(100),
            mdefense: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn start_qte_runtime(
    attackers: Vec<FightEntityInfo>,
    defenders: Vec<FightEntityInfo>,
) -> BattleRuntime {
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: attackers,
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: defenders,
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut runtime = BattleRuntime::new(
        crate::catalog::BattleCatalog::new(crate::test_support::game_data()),
        fight,
        RuntimeOptions {
            wire_schema: FightWireSchema::V3_9,
            ..Default::default()
        },
    )
    .unwrap();
    runtime.start_round(None).unwrap();
    runtime
}

#[test]
fn qte_tag_emits_top_level_qteplugincreate_after_enter_fight_buffs_and_before_energy() {
    let lilya = build_hero(10, 3155, 1, 0, 1);
    let thirty_seven = build_hero(20, 3066, 2, 306601, 2);
    crate::test_support::init_config();
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![lilya, thirty_seven],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![dummy_defender(-1, 50_000)],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut runtime = BattleRuntime::new(
        crate::catalog::BattleCatalog::new(crate::test_support::game_data()),
        fight,
        RuntimeOptions {
            wire_schema: FightWireSchema::V3_9,
            ..Default::default()
        },
    )
    .unwrap();
    let start_round = runtime.start_round(None).unwrap();
    let steps = &start_round.fight_step;
    let buff_step_idx = steps
        .iter()
        .position(|step| {
            step_effects(std::slice::from_ref(step)).iter().any(|e| {
                e.effect_type == Some(EffectType::Buffadd as i32) && e.effect_num == Some(31550007)
            })
        })
        .expect("5021 EnterFight grants QTETag buff 31550007");
    let create_step_idx = steps
        .iter()
        .position(|step| {
            step.act_id == Some(0)
                && step
                    .act_effect
                    .iter()
                    .any(|e| e.effect_type == Some(EffectType::Qteplugincreate as i32))
        })
        .expect("BattleStart emits top-level QTEPLUGINCREATE");
    let energy_step_idx = steps
        .iter()
        .position(|step| {
            step_effects(std::slice::from_ref(step))
                .iter()
                .any(|e| e.effect_type == Some(EffectType::Qtepluginupdate as i32))
        })
        .expect("EnterFight stage 5 emits QTEPLUGINUPDATE");
    assert!(buff_step_idx < create_step_idx);
    assert!(create_step_idx < energy_step_idx);
}

fn step_effects(steps: &[sonettobuf::FightStep]) -> Vec<&sonettobuf::ActEffect> {
    let mut out = Vec::new();
    fn visit_step<'a>(step: &'a sonettobuf::FightStep, out: &mut Vec<&'a sonettobuf::ActEffect>) {
        for effect in &step.act_effect {
            out.push(effect);
            if let Some(nested) = effect.fight_step.as_ref() {
                visit_step(nested, out);
            }
        }
    }
    for step in steps {
        visit_step(step, &mut out);
    }
    out
}

#[test]
fn qte_tag_and_energy_pips_track_max_threshold_and_overflow() {
    let lilya = build_hero(10, 3155, 1, 0, 1);
    let thirty_seven = build_hero(20, 3066, 2, 306601, 2);
    let mut runtime =
        start_qte_runtime(vec![lilya, thirty_seven], vec![dummy_defender(-1, 50_000)]);

    let info = runtime
        .managers
        .qte
        .wire_info(1)
        .expect("QTETag should create attacker state");
    assert_eq!(info.max, Some(10));
    assert_eq!(info.threshold, Some(6));
    assert_eq!(info.real_max, Some(15));
    assert_eq!(info.status, Some(0));
    // Lilya P1 EnterFight (31551140) grants 6 pips; 37 E2 EnterFight (306621481) grants 2 pips.
    assert_eq!(info.r#type.len(), 8);
    assert!(runtime.managers.qte.can_enter_round(1));

    // Fill to real_max (15) to verify overflow storage on EnterRound and restoration on ExitRound.
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(60340, "CreateQTEEnergy"),
    };
    runtime
        .managers
        .qte
        .execute(QteCommand::AddEnergy {
            origin,
            team_type: 1,
            energy_type: 2,
            count: 10,
        })
        .unwrap();
    assert_eq!(runtime.managers.qte.active_pip_count(1), 15);

    let enter_round = runtime.enter_qte_round().unwrap();
    assert_eq!(enter_round.qte_total_hurt, Some(0));
    assert_eq!(runtime.managers.qte.status(1), 1);
    assert_eq!(runtime.managers.qte.active_pip_count(1), 10);
    assert!(step_effects(&enter_round.fight_step).iter().any(|e| {
        e.effect_type == Some(EffectType::Qteroundchange as i32) && e.effect_num == Some(1)
    }));

    // While QTE is active, 37's `is_qte_block` passives are hidden from skill discovery.
    let pool = crate::engine::skill::target::TargetPool::from_fight(&runtime.fight);
    let active_sources = crate::engine::skill::subscriber::active_skills(&pool, &runtime.managers);
    let thirty_seven_skills: Vec<i32> = active_sources
        .into_iter()
        .filter(|(owner_uid, _)| *owner_uid == 20)
        .map(|(_, skill_id)| skill_id)
        .collect();
    assert!(!thirty_seven_skills.contains(&306601951));
}

#[test]
fn full_pursuit_cycle_executes_opcodes_replacement_origin_damage_pity_and_finisher() {
    let lilya = build_hero(10, 3155, 1, 0, 1);
    let thirty_seven = build_hero(20, 3066, 2, 306601, 2);
    let mut runtime = start_qte_runtime(
        vec![lilya, thirty_seven],
        vec![dummy_defender(-1, 5_000_000)],
    );

    // Enqueue deterministic permille rolls: first succeeds (0 < 400),
    // subsequent rolls miss (999) so [1178] exercises pity escalation (400 -> 700 -> 1000).
    runtime
        .determinism
        .enqueue_permille_rolls([0, 999, 999, 999, 999, 999, 999, 999, 999, 999, 999]);

    let enter_round = runtime.enter_qte_round().unwrap();
    assert_eq!(enter_round.qte_total_hurt, Some(0));

    // [501000] from 37 P2 (306621521) grants 306602091/306602111 on defender and 306600113 on 37.
    assert!(runtime.managers.buff.has_buff_id(-1, 306602091));
    assert!(runtime.managers.buff.has_buff_id(-1, 306602111));
    assert!(runtime.managers.buff.has_buff_id(20, 306600113));

    // Grant Lilya 2 stacks of 31550008 for [60343] ReplaceQTESkill (31551151 -> 31551152),
    // and grant 37 buff 306602071 ([1177] QTEOriginDamage) before Lilya casts.
    let origin = CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(1, "AddBuff"),
    };
    for _ in 0..2 {
        runtime
            .managers
            .execute_buff(BuffCommand::Grant(BuffGrant {
                origin,
                source_uid: 10,
                target_uid: 10,
                buff_id: 31550008,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            }))
            .unwrap();
    }
    runtime
        .managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin,
            source_uid: 20,
            target_uid: 20,
            buff_id: 306602071,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap();

    // Spend 1 pip on Lilya -> casts replaced 31551152, triggers [1177] QTEOriginDamage & [1178] pity hit.
    let step1 = runtime.use_qte_skill(10, -1).unwrap();
    let pips_after_lilya_1 = runtime.managers.qte.active_pip_count(1);
    assert_eq!(pips_after_lilya_1, 7);
    assert!(step1.qte_total_hurt.unwrap_or_default() > 0);
    assert!(
        step_effects(&step1.fight_step).iter().any(|e| {
            e.effect_type == Some(EffectType::Origindamage as i32)
                && e.hurt_info.as_ref().and_then(|h| h.buff_act_id) == Some(1177)
        }),
        "[1177] QTEOriginDamage should trigger on allied QTE hit"
    );
    assert!(
        step_effects(&step1.fight_step).iter().any(|e| {
            e.effect_type == Some(EffectType::None as i32) && e.buff_act_id == Some(1177)
        }),
        "[1177] QTEOriginDamage marker should fire alongside OriginDamage"
    );
    assert!(!runtime.managers.buff.has_buff_id(20, 306602071));
    assert!(
        runtime.managers.buff.has_buff_id(20, 306600081),
        "[1178] QTEAllyAddBuff should grant 306600081 on winning roll"
    );

    // Next, 37 casts her QTE skill (20 -> -1): [1176] 306600081 makes it free (pips stay 7) and [811210] grants +1 Moxie.
    runtime
        .managers
        .execute_ex_point(
            ExPointCommand::Set(ExPointSet {
                origin,
                source_uid: 20,
                target_uid: 20,
                value: 1,
                config_effect: 0,
                effect_type: 0,
            }),
            false,
        )
        .unwrap();
    let moxie_before = runtime.managers.ex_point.get(20);
    assert_eq!(moxie_before, 1);
    let _step2 = runtime.use_qte_skill(20, -1).unwrap();
    assert_eq!(runtime.managers.qte.active_pip_count(1), 7);
    assert!(!runtime.managers.buff.has_buff_id(20, 306600081));
    assert_eq!(runtime.managers.ex_point.get(20), 2);

    // Spend remaining pips via Lilya (and any free [1178] pity casts on 37) until Finisher status=2 begins.
    let mut lilya_uses = 1_i32;
    let mut thirty_seven_uses = 1_i32;
    for _ in 0..32 {
        if runtime.managers.qte.status(1) != 1 {
            break;
        }
        if runtime.managers.buff.has_buff_id(20, 306600081) {
            let _ = runtime.use_qte_skill(20, -1).unwrap();
            thirty_seven_uses += 1;
        } else {
            let _ = runtime.use_qte_skill(10, -1).unwrap();
            lilya_uses += 1;
        }
    }
    assert!(
        thirty_seven_uses > 1,
        "pity escalation on [1178] should grant at least one additional free QTE cast"
    );
    assert_eq!(runtime.managers.qte.active_pip_count(1), 0);
    assert_eq!(runtime.managers.qte.status(1), 2);
    assert!(runtime.managers.qte.action_count(1) >= 8);

    // Cast Lilya Finisher (31551153 with [60344] SkillRateUpByQTEActionCount).
    let finisher = runtime.use_qte_skill(10, -1).unwrap();
    lilya_uses += 1;
    assert_eq!(runtime.managers.qte.status(1), 0);
    assert!(!runtime.managers.qte.is_active());
    assert!(finisher.qte_total_hurt.unwrap_or_default() > 0);
    assert!(step_effects(&finisher.fight_step).iter().any(|e| {
        e.effect_type == Some(EffectType::Qteroundchange as i32) && e.effect_num == Some(0)
    }));
    // [502000] cleared all temporary QTE buffs.
    assert!(!runtime.managers.buff.has_buff_id(-1, 306602091));
    assert!(!runtime.managers.buff.has_buff_id(-1, 306602111));
    assert!(!runtime.managers.buff.has_buff_id(20, 306600113));

    // Statistics recorded QTE skill use counts.
    let stats = runtime.attack_statistics();
    assert!(
        stats
            .iter()
            .any(|s| s.hero_uid == Some(10) && s.qte_skill_use_count == Some(lilya_uses))
    );
    assert!(
        stats
            .iter()
            .any(|s| s.hero_uid == Some(20) && s.qte_skill_use_count == Some(thirty_seven_uses))
    );
}
