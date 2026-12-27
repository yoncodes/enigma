use sonettobuf::ClothSkillInfo;

use crate::engine::{
    fight::rules::Side,
    manager::BattleManagers,
    runtime::ClothSkillType,
    skill::{
        behavior, buff_act,
        effect::SkillEffectCatalog,
        target::{TargetContext, TargetPool},
    },
};

pub(super) fn recommend(
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    context: TargetContext,
    preferred_target: Option<i64>,
    allow_enter: bool,
) -> Option<ClothSkillInfo> {
    let target_uid = resolve_target(managers, pool, preferred_target)?;
    let status = managers.qte.status(1);

    match status {
        0 => {
            if !allow_enter || !managers.qte.is_full(1) {
                return None;
            }
            let has_usable = select_active_caster(managers, pool, catalog, context).is_some()
                || select_finisher_caster(managers, pool).is_some();
            has_usable.then_some(ClothSkillInfo {
                skill_id: Some(0),
                from_id: Some(0),
                to_id: Some(0),
                r#type: Some(ClothSkillType::EnterQteRound as i32),
            })
        }
        1 => {
            let from_id = select_active_caster(managers, pool, catalog, context)?;
            Some(ClothSkillInfo {
                skill_id: Some(0),
                from_id: Some(from_id),
                to_id: Some(target_uid),
                r#type: Some(ClothSkillType::UseQteSkill as i32),
            })
        }
        2 => {
            let from_id = select_finisher_caster(managers, pool)?;
            Some(ClothSkillInfo {
                skill_id: Some(0),
                from_id: Some(from_id),
                to_id: Some(target_uid),
                r#type: Some(ClothSkillType::UseQteSkill as i32),
            })
        }
        _ => None,
    }
}

fn resolve_target(
    managers: &BattleManagers,
    pool: &TargetPool,
    preferred_target: Option<i64>,
) -> Option<i64> {
    if let Some(uid) = preferred_target
        && pool.entity(uid).is_some()
        && Side::Defender.is(pool.team_type(uid))
        && managers.hp.current(uid) > 0
    {
        return Some(uid);
    }
    pool.entities()
        .find(|entity| {
            Side::Defender.is(pool.team_type(entity.uid)) && managers.hp.current(entity.uid) > 0
        })
        .map(|entity| entity.uid)
}

fn select_active_caster(
    managers: &BattleManagers,
    pool: &TargetPool,
    catalog: &SkillEffectCatalog,
    context: TargetContext,
) -> Option<i64> {
    type ActiveCandidate = ((bool, bool, std::cmp::Reverse<i32>), i64);

    let catalog_data = managers.catalog();
    let mut best: Option<ActiveCandidate> = None;

    for uid in managers.entity.alive_combatants(1, &managers.hp) {
        let Some(group_id) = managers.entity.qte_skill_group(uid) else {
            continue;
        };
        let Some(group) = catalog_data.qte_skill_group(group_id) else {
            continue;
        };
        if group.active_id <= 0 {
            continue;
        }
        let skill_id = behavior::qte::resolve_replaced_skill(
            managers,
            pool,
            catalog,
            uid,
            group.active_id,
            TargetContext {
                runtime_target_uid: uid,
                ..context
            },
        );
        let free_cast = buff_act::qte_cost_modify::free_cast_buff(managers, uid).is_some();
        let affordable = free_cast
            || match catalog_data.qte_power_cost(skill_id) {
                Some((energy_type, count)) => {
                    managers.qte.has_pips(1, energy_type, count.max(0) as usize)
                }
                None => true,
            };
        if !affordable {
            continue;
        }
        let position = pool
            .entity(uid)
            .map(|entity| entity.position)
            .unwrap_or(i32::MAX);
        let key = (free_cast, group.end_id > 0, std::cmp::Reverse(position));
        if best.is_none_or(|(best_key, _)| key > best_key) {
            best = Some((key, uid));
        }
    }

    best.map(|(_, uid)| uid)
}

fn select_finisher_caster(managers: &BattleManagers, pool: &TargetPool) -> Option<i64> {
    let catalog_data = managers.catalog();
    let mut best: Option<(i32, i64)> = None;

    for uid in managers.entity.alive_combatants(1, &managers.hp) {
        let Some(group_id) = managers.entity.qte_skill_group(uid) else {
            continue;
        };
        let Some(group) = catalog_data.qte_skill_group(group_id) else {
            continue;
        };
        if group.end_id <= 0 {
            continue;
        }
        let position = pool
            .entity(uid)
            .map(|entity| entity.position)
            .unwrap_or(i32::MAX);
        if best.is_none_or(|(best_pos, _)| position < best_pos) {
            best = Some((position, uid));
        }
    }

    best.map(|(_, uid)| uid)
}

#[cfg(test)]
mod tests {
    use sonettobuf::{AutoRoundRequest, BuffInfo, Fight, FightEntityInfo, FightQteInfo, FightTeam};

    use crate::engine::{
        auto_battle,
        manager::BattleManagers,
        round::state::RoundState,
        runtime::{ClothSkillType, determinism::RoundDeterminism},
        skill::effect::SkillEffectCatalog,
    };

    fn pursuit_fight(status: i32, pips: Vec<i32>, ally2_buffs: Vec<BuffInfo>) -> Fight {
        Fight {
            version: Some(7),
            battle_id: Some(109400001),
            attacker: Some(FightTeam {
                entitys: vec![
                    FightEntityInfo {
                        uid: Some(10),
                        model_id: Some(3155),
                        position: Some(1),
                        team_type: Some(1),
                        current_hp: Some(10000),
                        qte_skill_group: Some(315500),
                        ..Default::default()
                    },
                    FightEntityInfo {
                        uid: Some(20),
                        model_id: Some(3066),
                        position: Some(2),
                        team_type: Some(1),
                        current_hp: Some(10000),
                        qte_skill_group: Some(306600),
                        buffs: ally2_buffs,
                        ..Default::default()
                    },
                ],
                qte_info: Some(FightQteInfo {
                    max: Some(10),
                    r#type: pips,
                    threshold: Some(6),
                    status: Some(status),
                    real_max: Some(15),
                }),
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-3),
                    model_id: Some(109400001),
                    position: Some(1),
                    team_type: Some(2),
                    current_hp: Some(100000),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    fn plan_auto(fight: &Fight) -> sonettobuf::AutoRoundReply {
        crate::test_support::init_config();
        let db = config::configs::get();
        let managers = BattleManagers::seeded_with_catalog(
            crate::catalog::BattleCatalog::new(db),
            fight,
            crate::engine::fight::versions::FightVersion::V7,
        )
        .unwrap();
        let catalog = SkillEffectCatalog::from_game_db(db);
        let round_state = RoundState {
            cur_round: 3,
            act_point: 4,
            ..Default::default()
        };
        let determinism = RoundDeterminism::default();
        let request = AutoRoundRequest {
            to_id: Some(-3),
            ..Default::default()
        };
        auto_battle::plan(
            &request,
            auto_battle::RoundSnapshot {
                fight,
                managers: &managers,
                catalog: &catalog,
                round_state: &round_state,
                determinism: &determinism,
                ally_aims: &[],
                card_pick: None,
            },
            Vec::new(),
            false,
        )
        .unwrap()
    }

    #[test]
    fn enters_pursuit_qte_only_when_gauge_is_full() {
        let partial = pursuit_fight(0, vec![2; 8], Vec::new());
        let reply = plan_auto(&partial);
        assert_eq!(reply.cloth_skill.and_then(|c| c.r#type), Some(0));

        let full = pursuit_fight(0, vec![2; 10], Vec::new());
        let reply = plan_auto(&full);
        assert!(reply.opers.is_empty());
        let cloth = reply.cloth_skill.unwrap();
        assert_eq!(cloth.r#type, Some(ClothSkillType::EnterQteRound as i32));
        assert_eq!(cloth.from_id, Some(0));
        assert_eq!(cloth.to_id, Some(0));
    }

    #[test]
    fn prioritizes_free_cast_then_finisher_dps_then_finisher_phase() {
        let paid = pursuit_fight(1, vec![2; 6], Vec::new());
        let reply = plan_auto(&paid);
        assert!(reply.opers.is_empty());
        let cloth = reply.cloth_skill.unwrap();
        assert_eq!(cloth.r#type, Some(ClothSkillType::UseQteSkill as i32));
        assert_eq!(cloth.from_id, Some(10));
        assert_eq!(cloth.to_id, Some(-3));

        let free_cast = pursuit_fight(
            1,
            vec![2; 6],
            vec![BuffInfo {
                uid: Some(5570),
                buff_id: Some(306600081),
                from_uid: Some(20),
                layer: Some(1),
                ..Default::default()
            }],
        );
        let reply = plan_auto(&free_cast);
        let cloth = reply.cloth_skill.unwrap();
        assert_eq!(cloth.r#type, Some(ClothSkillType::UseQteSkill as i32));
        assert_eq!(cloth.from_id, Some(20));
        assert_eq!(cloth.to_id, Some(-3));

        let finisher = pursuit_fight(2, Vec::new(), Vec::new());
        let reply = plan_auto(&finisher);
        let cloth = reply.cloth_skill.unwrap();
        assert_eq!(cloth.r#type, Some(ClothSkillType::UseQteSkill as i32));
        assert_eq!(cloth.from_id, Some(10));
        assert_eq!(cloth.to_id, Some(-3));
    }
}
