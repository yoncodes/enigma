use super::*;

use sonettobuf::effect_type_enum::EffectType;

const ENTER: i32 = 530000151;
const ENCOUNTER: i32 = 530000141;
const FACADE: i32 = 530000111;
const REVEALED: i32 = 530000112;

fn combatant(uid: i64, position: i32, hp: i32, passives: Vec<i32>) -> FightEntityInfo {
    FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(hp),
        position: Some(position),
        passive_skill: passives,
        ..Default::default()
    }
}

#[test]
fn defender_reserve_encounter_waits_for_defender_start() {
    init_config();
    let mut fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![combatant(10, 1, 100, vec![])],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![combatant(-1, 1, 0, vec![])],
            sub_entitys: vec![combatant(-2, -1, 100, vec![ENTER, ENCOUNTER])],
            device_area: Some(Default::default()),
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut managers = BattleManagers::seeded(&fight);
    let promotions = managers.promote_reserves(&mut fight);
    managers.sync_roster(&fight);
    let pool = TargetPool::from_fight(&fight);
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [ENTER, ENCOUNTER], []);
    let mut determinism = RoundDeterminism::default();
    let context = TargetContext {
        defender_start_round: Some(1),
        ..Default::default()
    };

    run_defender_reserve_entries(
        BattleAccess::new(&mut managers, &pool, &catalog, &mut determinism, context),
        &promotions,
        &[-1],
    )
    .unwrap();
    assert!(managers.buff.has_buff_id(-2, FACADE));
    assert!(!managers.buff.has_buff_id(-2, REVEALED));

    let before = run_before_ai_round_start(
        BattleAccess::new(&mut managers, &pool, &catalog, &mut determinism, context),
        1,
        &[],
        Some(2),
    )
    .unwrap();
    let steps = crate::engine::packet::timeline::project_test(&before.frames).unwrap();
    assert!(
        steps
            .iter()
            .flat_map(|step| &step.act_effect)
            .any(|effect| {
                effect.effect_type == Some(EffectType::Devicepowerclear as i32)
                    && effect.team_type == Some(2)
            })
    );
    assert!(!managers.buff.has_buff_id(-2, REVEALED));

    let entry = |managers: &mut BattleManagers, determinism: &mut RoundDeterminism| {
        activate_defenders(BattleAccess::new(
            managers,
            &pool,
            &catalog,
            determinism,
            context,
        ))
        .unwrap()
    };
    let activated = entry(&mut managers, &mut determinism);
    assert!(managers.buff.has_buff_id(-2, REVEALED));
    assert!(!activated.frames.is_empty());
    assert!(entry(&mut managers, &mut determinism).frames.is_empty());
}

#[test]
fn immediate_encounter_routes_keep_their_entry_event() {
    init_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [ENCOUNTER], []);
    for (version, uid, entry) in [
        (6, -1, EntityEntry::Reserve),
        (7, 10, EntityEntry::Reserve),
        (7, -1, EntityEntry::Wave),
    ] {
        let roster = FightTeam {
            entitys: vec![combatant(uid, 1, 100, vec![ENCOUNTER])],
            ..Default::default()
        };
        let fight = Fight {
            version: Some(version),
            attacker: (uid > 0).then(|| roster.clone()),
            defender: (uid < 0).then_some(roster),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);
        drain::run_owner_event(
            &mut managers,
            &pool,
            &catalog,
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            BattleEvent::EntityEntered {
                target_uid: uid,
                entry,
            },
            &[uid],
        )
        .unwrap();
        assert!(
            managers.buff.has_buff_id(uid, REVEALED),
            "{version:?} {entry:?}"
        );
    }
}
