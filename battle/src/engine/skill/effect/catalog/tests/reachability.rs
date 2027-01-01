use super::*;

#[test]
fn configured_behaviors_keep_their_effect_and_slot_identity() {
    init_config();
    let catalog = SkillEffectCatalog::from_game_db(config::configs::get());
    let mut shell_rules = 0;

    for (&effect_id, entry) in &catalog.effects {
        for (index, slot) in entry.parsed.slots.iter().enumerate() {
            if slot.behavior.spec.kind
                != crate::engine::skill::behavior::classify::BehaviorKind::ShellUseSkill
            {
                continue;
            }
            shell_rules += 1;
            assert_eq!(slot.behavior.effect_id, effect_id);
            assert_eq!(slot.behavior.slot, index as u8 + 1);
        }
    }

    assert!(shell_rules > 0);
}

#[test]
fn fight_catalog_excludes_unrelated_heroes() {
    init_config();
    let fight = Fight {
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                passive_skill: vec![31270148],
                skill_group1: vec![31270111],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };

    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);

    assert!(catalog.get(31270148).is_some());
    assert!(catalog.get(31270111).is_some());
    assert!(catalog.get(31430141).is_none());
}

#[test]
fn interval_skills_are_identified_by_their_stop_behavior() {
    init_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [31450111, 31450121], []);

    assert!(catalog.is_interval(31450111));
    assert!(!catalog.is_interval(31450121));
}

#[test]
fn fight_catalog_includes_assist_boss_active_skills() {
    init_config();
    let fight = Fight {
        attacker: Some(sonettobuf::FightTeam {
            assist_boss_info: Some(sonettobuf::AssistBossInfo {
                skills: vec![sonettobuf::AssistBossSkillInfo {
                    skill_id: Some(116331205),
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        }),
        ..Default::default()
    };

    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);

    assert!(catalog.get(116331205).is_some());
}

#[test]
fn fight_catalog_compiles_enigmas_round_start_field_condition() {
    init_config();
    let fight = Fight {
        defender: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                passive_skill: vec![31430149],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };

    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);
    let effect = catalog.get(31430149).unwrap();

    assert!(catalog.issues(31430149).is_empty());
    assert!(effect.slots.iter().all(|slot| slot.compiled_route.is_ok()));
}

#[test]
fn dynamic_current_battle_roots_compile_enigmas_field_condition() {
    init_config();
    let mut catalog = SkillEffectCatalog::default();

    catalog.extend_roots_and_warn(config::configs::get(), [31430149], []);

    assert!(catalog.issues(31430149).is_empty());
    assert!(
        catalog
            .get(31430149)
            .unwrap()
            .slots
            .iter()
            .all(|slot| slot.compiled_route.is_ok())
    );
    assert!(catalog.get(31430149).is_some());
    assert!(catalog.get(31270148).is_none());
}

#[test]
fn add_summoned_expands_configured_unique_skills() {
    init_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [307401612], []);

    assert!(catalog.get(307401612).is_some());
    assert!(catalog.get(307401711).is_some());
    assert!(catalog.get(307401721).is_some());
}

#[test]
fn eagle_exit_cleanup_compiles_its_exact_buff_family_dispel() {
    init_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [30060141], []);
    let effect = catalog.get(30060141).unwrap();

    assert!(catalog.issues(30060141).is_empty());
    let cleanup = effect
        .slots
        .iter()
        .filter(|slot| {
            slot.behavior.spec.key.opcode == 90002
                && slot.behavior.spec.key.type_name == "Disperse2"
        })
        .collect::<Vec<_>>();
    assert_eq!(cleanup.len(), 2);
    assert!(cleanup.iter().all(|slot| slot.compiled_route.is_ok()));
    assert!(cleanup.iter().all(|slot| slot.target.code == 202));
}

#[test]
fn exact_enemy_damage_routes_compile_without_runtime_gaps() {
    init_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [260341, 750331], [5112]);

    for skill_id in [260341, 750331] {
        let effect = catalog.get(skill_id).unwrap();
        assert!(catalog.issues(skill_id).is_empty());
        assert!(effect.slots.iter().all(|slot| slot.compiled_route.is_ok()));
        assert!(
            effect
                .slots
                .iter()
                .all(|slot| crate::engine::skill::behavior::has_destination(&slot.behavior))
        );
    }
}

#[test]
fn joe_missing_hp_rate_condition_compiles_as_an_active_modifier() {
    init_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [30940171], []);
    let effect = catalog.get(30940171).unwrap();

    assert!(catalog.issues(30940171).is_empty());
    assert!(effect.slots.iter().all(|slot| slot.compiled_route.is_ok()));
    assert_eq!(effect.slots[0].conditions[0].opcode, 623203);
    assert!(crate::engine::skill::behavior::has_destination(
        &effect.slots[0].behavior
    ));
}

#[test]
fn missing_hp_attack_and_defense_modifiers_compile_as_separate_exact_lanes() {
    init_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [342440140], []);
    let effect = catalog.get(342440140).unwrap();

    assert!(catalog.issues(342440140).is_empty());
    assert!(effect.slots.iter().all(|slot| slot.compiled_route.is_ok()));
    assert_eq!(effect.slots[0].conditions[0].opcode, 623204);
    assert_eq!(effect.slots[1].conditions[0].opcode, 623203);
    assert!(
        effect
            .slots
            .iter()
            .all(|slot| crate::engine::skill::behavior::has_destination(&slot.behavior))
    );
}

#[test]
fn anjo_negative_status_rate_condition_compiles_as_an_active_modifier() {
    init_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [31000441], []);
    let effect = catalog.get(31000441).unwrap();

    assert!(catalog.issues(31000441).is_empty());
    assert!(effect.slots.iter().all(|slot| slot.compiled_route.is_ok()));
    assert_eq!(effect.slots[1].conditions[0].opcode, 539203);
    assert!(crate::engine::skill::behavior::has_destination(
        &effect.slots[1].behavior
    ));
}

#[test]
fn kaalaa_baunaa_planet_removal_compiles_through_its_exact_behavior() {
    init_config();
    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [307001333], []);
    let effect = catalog.get(307001333).unwrap();

    assert!(catalog.issues(307001333).is_empty());
    assert!(effect.slots.iter().all(|slot| slot.compiled_route.is_ok()));
    assert_eq!(effect.slots[1].behavior.spec.key.opcode, 60252);
    assert_eq!(
        effect.slots[1].behavior.spec.kind,
        crate::engine::skill::behavior::classify::BehaviorKind::DisperseForce3
    );
    assert!(crate::engine::skill::behavior::has_destination(
        &effect.slots[1].behavior
    ));
}

#[test]
fn entering_entities_extend_the_scoped_catalog_from_their_own_roots() {
    init_config();
    let mut catalog = SkillEffectCatalog::default();
    let entrant = sonettobuf::FightEntityInfo {
        passive_skill: vec![2531, 2370],
        ..Default::default()
    };

    catalog.extend_entities_and_warn(config::configs::get(), [&entrant]);

    assert!(catalog.get(2531).is_some());
    assert!(catalog.get(2370).is_some());
    assert!(catalog.get(31270148).is_none());
}

#[test]
fn fight_catalog_follows_heat_scale_cast_skills() {
    init_config();

    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [], [31340021]);

    assert!(catalog.get(31345153).is_some());
}

#[test]
fn fight_catalog_follows_master_halo_linked_passives() {
    init_config();

    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [31260143], []);

    assert!(catalog.get(31260183).is_some());
}

#[test]
fn fight_catalog_follows_paper_circle_continuation_skill() {
    init_config();

    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [], [31050131]);

    assert!(catalog.get(31050151).is_some());
}

#[test]
fn fight_catalog_follows_ancient_ritual_links() {
    init_config();
    for (channel, bane) in [(31040004, 31040001), (31040014, 31040013)] {
        let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [], [channel]);
        assert!(catalog.get(310401311).is_some());
        assert!(catalog.reachable_buffs.contains(&bane));
    }
}

#[test]
fn fight_catalog_follows_count_continue_channel_skill() {
    init_config();

    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [], [31000133]);

    assert!(catalog.get(31000193).is_some());
}

#[test]
fn fight_catalog_follows_buff_act_linked_skill_aliases() {
    init_config();

    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [], [31260131]);

    assert!(catalog.get(31260171).is_some());
    assert_eq!(catalog.damage_rate(31260171), 1300);

    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [], [31200184]);
    assert!(catalog.get(31200192).is_some());
}

#[test]
fn fight_catalog_follows_shield_counter_skill() {
    init_config();

    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [], [30940181]);

    assert!(catalog.get(30940171).is_some());
}

#[test]
fn scoped_catalog_keeps_base_skill_separate_from_breaklevel_upgrade() {
    init_config();

    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [30860143], []);

    assert!(catalog.get(30860143).is_some());
    assert!(catalog.issues(30860143).is_empty());
    assert!(catalog.get(30861143).is_none());
}

#[test]
fn scoped_catalog_follows_buff_replacement_passive_links() {
    init_config();

    let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [], [116385669]);

    assert!(catalog.reachable_buffs.contains(&116385670));
    assert!(catalog.get(116385685).is_some());
}

#[test]
fn scoped_catalog_follows_buff_owned_charge_linked_skill() {
    init_config();
    for (buff_id, skill_id) in [
        (115370004, 30110131),
        (31460141, 31460181),
        (31460142, 31460182),
        (31460143, 31460183),
    ] {
        let catalog = SkillEffectCatalog::from_roots(config::configs::get(), [], [buff_id]);
        assert!(catalog.reachable_buffs.contains(&buff_id));
        assert!(catalog.get(skill_id).is_some());
    }
}

#[test]
fn scoped_catalog_follows_configured_hero_upgrade_outcomes() {
    init_config();
    let fight = Fight {
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                passive_skill: vec![30860151],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };

    let catalog = SkillEffectCatalog::from_fight(config::configs::get(), &fight);

    assert!(catalog.get(30861111).is_some());
    assert!(catalog.get(30861121).is_some());
    assert!(catalog.get(30861131).is_some());
    assert!(catalog.get(30861171).is_some());
    assert!(catalog.issues(30861171).is_empty());
    assert!(catalog.compiled_subscription_lanes(30861171).is_ok());
    assert!(catalog.reachable_buffs.contains(&30860173));
}

#[test]
fn extended_card_root_loads_its_configured_choices() {
    init_config();
    let db = config::configs::get();
    let mut catalog = SkillEffectCatalog::from_roots(db, [312001215, 31200164, 31200231], []);

    assert!(catalog.get(31200165).is_none());
    assert!(catalog.get(31200232).is_none());

    catalog.extend_roots(db, [312001225], []);

    assert!(catalog.get(312001225).is_some());
    assert!(catalog.get(31200165).is_some());
    assert!(catalog.get(31200232).is_some());
    assert!(catalog.get(31430141).is_none());
}

#[test]
fn monster_change_model_closure_preloads_toughness_passive_skills() {
    init_config();
    let db = config::configs::get();
    let catalog = SkillEffectCatalog::from_roots(db, [119401164], []);

    assert!(catalog.get(119401151).is_some());
    assert!(catalog.get(119401157).is_some());
    assert!(catalog.reachable_buffs.contains(&119401151));
}

#[test]
fn layer_gated_catalog_includes_every_configured_passive_before_activation() {
    use crate::engine::skill::buff_act::registry::{BuffActKind, resolve_feature};
    let db = crate::test_support::game_data();
    let mut slots = 0;
    let mut missing = Vec::new();
    for row in db.skill_buff.iter() {
        for raw in row.features.split('|') {
            let Some(feature) = resolve_feature(Some(db), raw) else {
                continue;
            };
            if feature.kind != Some(BuffActKind::AddPassiveSkillByLayer) {
                continue;
            }
            slots += 1;
            let [threshold, skill] = feature.args.as_slice() else {
                panic!("unexpected gated passive {raw}")
            };
            assert!(*threshold > 0);
            assert_eq!(feature.references(Some(db)).skills, [*skill]);
            let catalog = SkillEffectCatalog::from_roots(db, [], [row.id]);
            if db.skill.get(*skill).is_none() && db.skill_effect.get(*skill).is_none() {
                missing.push((row.id, *skill));
                assert!(catalog.get(*skill).is_none());
            } else {
                assert!(
                    catalog.get(*skill).is_some(),
                    "buff {} passive {skill}",
                    row.id
                );
            }
        }
    }
    assert_eq!(slots, 19);
    assert_eq!(missing, [(6255571, 6250704)]);
}
