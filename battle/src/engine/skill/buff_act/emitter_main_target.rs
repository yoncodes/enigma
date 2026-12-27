use crate::engine::{
    manager::{BattleManagers, emitter},
    skill::{buff_act::registry::BuffActKind, target::TargetPool},
};

pub fn supports(args: &[i32]) -> bool {
    args.is_empty()
}

pub fn resolve(managers: &BattleManagers, pool: &TargetPool, source_uid: i64) -> Option<i64> {
    if source_uid != emitter::UID {
        return None;
    }
    pool.field_enemies(source_uid)
        .into_iter()
        .find(|enemy| {
            managers.hp.current(enemy.uid) > 0
                && managers
                    .buff
                    .has_buff_act_kind(enemy.uid, BuffActKind::EmitterMainTarget)
        })
        .map(|enemy| enemy.uid)
}

#[cfg(test)]
mod tests {
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, effect_type_enum::EffectType};

    use super::*;
    use crate::engine::skill::buff_act::{
        registry,
        wire::{self, WirePhase},
    };

    #[test]
    fn supports_only_empty_args_and_emits_emitter_main_target_marker() {
        assert!(supports(&[]));
        assert!(!supports(&[1]));
        assert_eq!(
            registry::kind(890, "EmitterMainTarget"),
            Some(BuffActKind::EmitterMainTarget)
        );
        let marker = wire::find(890, "EmitterMainTarget")
            .expect("890 EmitterMainTarget wire should be registered");
        assert_eq!(
            marker.markers(WirePhase::Add),
            &[EffectType::Emittermaintarget as i32]
        );
    }

    #[test]
    fn resolve_prioritizes_living_marked_enemy_for_emitter_only() {
        crate::test_support::init_config();
        let enemy = |uid: i64, hp: i32, marked: bool| FightEntityInfo {
            uid: Some(uid),
            team_type: Some(2),
            current_hp: Some(hp),
            buffs: marked
                .then(|| BuffInfo {
                    uid: Some(100 - uid),
                    buff_id: Some(30480231),
                    from_uid: Some(10),
                    duration: Some(3),
                    ..Default::default()
                })
                .into_iter()
                .collect(),
            ..Default::default()
        };
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    team_type: Some(1),
                    current_hp: Some(1_000),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![
                    enemy(-2, 1_000, false),
                    enemy(-3, 0, true),
                    enemy(-4, 1_000, true),
                ],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let pool = TargetPool::from_fight(&fight);

        assert_eq!(resolve(&managers, &pool, emitter::UID), Some(-4));
        assert_eq!(resolve(&managers, &pool, 10), None);
    }
}
