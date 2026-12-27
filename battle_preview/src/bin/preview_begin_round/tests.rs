use super::*;

#[test]
fn multiple_round_advances_require_each_ordered_transition_in_the_reply() {
    let previous = FightRound {
        cur_round: Some(1),
        ..Default::default()
    };
    let reply = |markers: &[i32]| FightRound {
        cur_round: Some(3),
        fight_step: markers
            .iter()
            .map(|&round| FightStep {
                act_effect: vec![sonettobuf::ActEffect {
                    effect_type: Some(EffectType::Changeround as i32),
                    effect_num: Some(round),
                    ..Default::default()
                }],
                ..Default::default()
            })
            .collect(),
        ..Default::default()
    };

    assert!(validate_captured_round_continuity(&previous, &reply(&[2, 3]), false, true).is_ok());
    assert!(validate_captured_round_continuity(&previous, &reply(&[2, 3]), false, false).is_err());
    for markers in [&[3][..], &[3, 2], &[2, 2, 3], &[2, 3, 4]] {
        assert!(
            validate_captured_round_continuity(&previous, &reply(markers), false, true).is_err()
        );
    }
    let extra = FightRound {
        cur_round: Some(2),
        ..reply(&[2])
    };
    assert!(validate_captured_round_continuity(&previous, &extra, true, true).is_err());
}

#[test]
fn auto_reply_diffs_report_each_mismatched_field() {
    let generated = serde_json::json!({
        "clothSkill": null,
        "devicesOpers": [{"uid": "10", "index": 2}],
        "opers": [{"param1": 3}],
        "toId": "-1"
    });
    let captured = serde_json::json!({
        "clothSkill": 4,
        "devicesOpers": [{"uid": "10", "index": 2}],
        "opers": [{"param1": 7}],
        "toId": "-2"
    });

    assert_eq!(
        auto_reply_diff_paths(&generated, &captured),
        ["/clothSkill", "/opers[0]/param1", "/toId"]
    );
}

#[test]
fn captured_round_continuity_rejects_skips_and_reversals() {
    let previous = FightRound {
        cur_round: Some(1),
        ..Default::default()
    };
    let skipped = FightRound {
        cur_round: Some(3),
        ..Default::default()
    };
    let reversed = FightRound {
        cur_round: Some(0),
        ..Default::default()
    };

    let error = validate_captured_round_continuity(&previous, &skipped, false, true).unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    assert!(error.to_string().contains("previous round 1"));
    assert!(error.to_string().contains("next round 3"));
    assert!(validate_captured_round_continuity(&previous, &reversed, false, true).is_err());
}

#[test]
fn captured_round_continuity_accepts_next_terminal_and_missing_evidence() {
    let previous = FightRound {
        cur_round: Some(3),
        ..Default::default()
    };
    let next = FightRound {
        cur_round: Some(4),
        ..Default::default()
    };
    let terminal = FightRound {
        is_finish: Some(true),
        ..next.clone()
    };
    assert!(validate_captured_round_continuity(&previous, &next, false, true).is_ok());
    assert!(validate_captured_round_continuity(&next, &terminal, false, true).is_ok());
    assert!(validate_captured_round_continuity(&FightRound::default(), &next, false, true).is_ok());
    assert!(validate_captured_round_continuity(&next, &FightRound::default(), false, true).is_ok());
}

#[test]
fn captured_round_continuity_accepts_same_round_from_extra_round_input() {
    let round = FightRound {
        cur_round: Some(4),
        ..Default::default()
    };

    assert!(validate_captured_round_continuity(&round, &round, false, true).is_err());
    assert!(validate_captured_round_continuity(&round, &round, true, true).is_ok());

    let maximum = FightRound {
        cur_round: Some(i32::MAX),
        ..Default::default()
    };
    assert!(validate_captured_round_continuity(&maximum, &maximum, false, true).is_err());
}

#[test]
fn captured_extra_round_reads_the_cloth_operation_type() {
    let path = std::env::temp_dir().join(format!(
        "enigma-extra-round-{}-{}.json",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::write(&path, r#"{"skillId":0,"fromId":"10","toId":"0","type":9}"#).unwrap();
    let input = capture::CapturedCloth {
        request: path.clone(),
        reply: None,
    };

    assert!(captured_extra_round(&[input]).unwrap());

    fs::remove_file(path).unwrap();
}

#[test]
fn captured_cloth_redeal_reads_the_observed_post_rank_hand() {
    let path = std::env::temp_dir().join(format!(
        "enigma-cloth-redeal-{}-{}.json",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let cards = vec![sonettobuf::CardInfo {
        uid: Some(10),
        skill_id: Some(31270122),
        ..Default::default()
    }];
    let reply = sonettobuf::UseClothSkillReply {
        round: Some(FightRound {
            fight_step: vec![FightStep {
                act_effect: vec![sonettobuf::ActEffect {
                    effect_type: Some(
                        sonettobuf::effect_type_enum::EffectType::Afterredealcard as i32,
                    ),
                    card_info_list: cards.clone(),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
    };
    fs::write(&path, serde_json::to_vec(&reply).unwrap()).unwrap();

    let round = captured_cloth_round(&path).unwrap();
    assert_eq!(captured_cloth_redeal(&round), Some(cards));

    fs::remove_file(path).unwrap();
}

#[test]
fn captured_cloth_draws_matches_positive_skill_id_only() {
    let drawn = sonettobuf::CardInfo {
        uid: Some(10),
        skill_id: Some(31446012),
        hero_id: Some(3149),
        ..Default::default()
    };
    let unrelated = sonettobuf::CardInfo {
        uid: Some(10),
        skill_id: Some(31490201),
        hero_id: Some(3149),
        ..Default::default()
    };
    let round = FightRound {
        fight_step: vec![FightStep {
            act_effect: vec![
                sonettobuf::ActEffect {
                    effect_type: Some(sonettobuf::effect_type_enum::EffectType::Addhandcard as i32),
                    effect_num: Some(0),
                    card_info: Some(unrelated),
                    ..Default::default()
                },
                sonettobuf::ActEffect {
                    effect_type: Some(sonettobuf::effect_type_enum::EffectType::Addhandcard as i32),
                    effect_num: Some(30010701),
                    card_info: Some(drawn.clone()),
                    ..Default::default()
                },
            ],
            ..Default::default()
        }],
        ..Default::default()
    };

    assert!(captured_cloth_draws(&round, 0).is_empty());
    assert_eq!(captured_cloth_draws(&round, 30010701), vec![drawn]);
}

#[test]
fn cloth_report_writes_the_generated_reply() {
    let directory = std::env::temp_dir().join(format!(
        "enigma-cloth-report-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let input_root = directory.join("captured");
    let output_root = directory.join("generated");
    fs::create_dir_all(&input_root).unwrap();
    let input = input_root.join("UseClothSkillReply_3.json");
    fs::write(&input, r#"{"round":{"curRound":3}}"#).unwrap();
    let generated = UseClothSkillReply {
        round: Some(FightRound {
            cur_round: Some(4),
            ..Default::default()
        }),
    };

    report_cloth_input(&input_root, &output_root, &input, &generated).unwrap();

    let output: serde_json::Value = serde_json::from_str(
        &fs::read_to_string(output_root.join(input.file_name().unwrap())).unwrap(),
    )
    .unwrap();
    assert_eq!(output["round"]["curRound"], 4);
    fs::remove_dir_all(directory).unwrap();
}

#[test]
fn cloth_input_discovery_returns_same_round_requests_in_capture_order() {
    let directory = std::env::temp_dir().join(format!(
        "enigma-cloth-inputs-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir(&directory).unwrap();
    for name in [
        "UseClothSkillRequest_3_20260804_192249_251.json",
        "UseClothSkillRequest_3.json",
        "UseClothSkillRequest_30.json",
        "UseClothSkillReply_3.json",
    ] {
        fs::write(directory.join(name), "{}").unwrap();
    }

    let paths = cloth_input_paths(&directory, 3).unwrap();

    assert_eq!(
        paths
            .iter()
            .filter_map(|path| path.file_name()?.to_str())
            .collect::<Vec<_>>(),
        vec![
            "UseClothSkillRequest_3.json",
            "UseClothSkillRequest_3_20260804_192249_251.json"
        ]
    );
    fs::remove_dir_all(directory).unwrap();
}

#[cfg(feature = "private-fixtures")]
#[test]
fn captured_same_round_cloth_input_runs_before_round_advance() {
    let db = init_config().unwrap();
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/battles/battle75/BeginRoundReply_1.json");
    let generated = generate_reply(db, &path).unwrap().0.round.unwrap();

    assert!(nested_steps(&generated).any(|step| step.act_id == Some(31340151)));
    assert!(nested_steps(&generated).any(|step| {
        step.act_effect.iter().any(|effect| {
            effect
                .fight
                .as_ref()
                .is_some_and(|fight| fight.cur_wave == Some(2))
        })
    }));
}

#[cfg(feature = "private-fixtures")]
#[test]
fn captured_version7_conduit_sentinel_keeps_activation_sequence() {
    fn contains_act(step: &FightStep, act_id: i32) -> bool {
        step.act_id == Some(act_id)
            || step
                .act_effect
                .iter()
                .filter_map(|effect| effect.fight_step.as_ref())
                .any(|nested| contains_act(nested, act_id))
    }
    fn parent_of(step: &FightStep, act_id: i32) -> Option<&FightStep> {
        if step.act_effect.iter().any(|effect| {
            effect
                .fight_step
                .as_ref()
                .is_some_and(|nested| nested.act_id == Some(act_id))
        }) {
            return Some(step);
        }
        step.act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
            .find_map(|nested| parent_of(nested, act_id))
    }

    let db = init_config().unwrap();
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/battles/battle72/BeginRoundReply_1.json");
    let generated = generate_reply(db, &path).unwrap().0.round.unwrap();
    let captured = captured_round(&path).unwrap();

    assert!(
        captured
            .fight_step
            .iter()
            .any(|step| contains_act(step, 31490121))
    );
    let signature = |round: &FightRound| {
        let parent = round
            .fight_step
            .iter()
            .find_map(|step| parent_of(step, 31490121))
            .unwrap();
        let nested = parent
            .act_effect
            .iter()
            .find_map(|effect| effect.fight_step.as_ref())
            .filter(|step| step.act_id == Some(31490121))
            .unwrap();
        (
            parent
                .act_effect
                .iter()
                .map(|effect| {
                    (
                        effect.effect_type,
                        effect.effect_num,
                        effect.reserve_str.clone(),
                    )
                })
                .collect::<Vec<_>>(),
            nested
                .act_effect
                .iter()
                .map(|effect| (effect.effect_type, effect.effect_num))
                .filter(|effect| {
                    *effect
                        == (
                            Some(sonettobuf::effect_type_enum::EffectType::Expointchange as i32),
                            Some(1),
                        )
                        || *effect
                            == (
                                Some(
                                    sonettobuf::effect_type_enum::EffectType::Counterchange as i32,
                                ),
                                Some(63),
                            )
                })
                .collect::<Vec<_>>(),
        )
    };

    let captured_signature = signature(&captured);
    assert_eq!(signature(&generated), captured_signature);
    assert_eq!(
        captured_signature.1,
        vec![
            (
                Some(sonettobuf::effect_type_enum::EffectType::Expointchange as i32),
                Some(1),
            ),
            (
                Some(sonettobuf::effect_type_enum::EffectType::Expointchange as i32),
                Some(1),
            ),
            (
                Some(sonettobuf::effect_type_enum::EffectType::Expointchange as i32),
                Some(1),
            ),
            (
                Some(sonettobuf::effect_type_enum::EffectType::Counterchange as i32),
                Some(63),
            ),
        ]
    );

    fn child_of(step: &FightStep, parent_id: i32, child_id: i32) -> Option<&FightStep> {
        if step.act_id == Some(parent_id) {
            return step.act_effect.iter().find_map(|effect| {
                effect
                    .fight_step
                    .as_ref()
                    .filter(|child| child.act_id == Some(child_id))
            });
        }
        step.act_effect
            .iter()
            .filter_map(|effect| effect.fight_step.as_ref())
            .find_map(|nested| child_of(nested, parent_id, child_id))
    }

    fn reaction_frame(round: &FightRound) -> &FightStep {
        round
            .fight_step
            .iter()
            .find_map(|step| child_of(step, 31490111, 31430151))
            .expect("Atomic active-ally reaction frame")
    }
    assert_eq!(reaction_frame(&captured).to_id, Some(263620439));
    let generated_reaction = reaction_frame(&generated);
    assert_eq!(generated_reaction.to_id, Some(263620439));
    assert!(
        generated_reaction
            .act_effect
            .iter()
            .all(|effect| effect.target_id == Some(263620439))
    );
}

#[cfg(feature = "private-fixtures")]
#[test]
fn captured_116385711_keeps_opening_owner_and_source_threshold_semantics() {
    fn contains_act(step: &FightStep, act_id: i32) -> bool {
        step.act_id == Some(act_id)
            || step
                .act_effect
                .iter()
                .filter_map(|effect| effect.fight_step.as_ref())
                .any(|nested| contains_act(nested, act_id))
    }
    fn real_damage_kill_values(round: &FightRound) -> (Vec<String>, Vec<String>) {
        fn collect(step: &FightStep, markers: &mut Vec<String>, buffs: &mut Vec<String>) {
            for effect in &step.act_effect {
                if let Some(info) = effect
                    .buff_act_info
                    .as_ref()
                    .filter(|info| info.act_id == Some(1028))
                {
                    markers.push(info.str_param.clone().unwrap_or_default());
                }
                if let Some(buff) = effect.buff.as_ref() {
                    buffs.extend(
                        buff.act_info
                            .iter()
                            .filter(|info| info.act_id == Some(1028))
                            .map(|info| info.str_param.clone().unwrap_or_default()),
                    );
                }
                if let Some(nested) = effect.fight_step.as_ref() {
                    collect(nested, markers, buffs);
                }
            }
        }

        let mut markers = Vec::new();
        let mut buffs = Vec::new();
        for step in &round.fight_step {
            collect(step, &mut markers, &mut buffs);
        }
        (markers, buffs)
    }

    let db = init_config().unwrap();
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("fixtures/battles/battle72/BeginRoundReply_1.json");
    let value = read_start_reply(&path).unwrap();
    let fight: Fight = serde_json::from_value(value["fight"].clone()).unwrap();
    let captured: FightRound = serde_json::from_value(value["round"].clone()).unwrap();
    let (ex_attributes, sp_attributes) =
        preview_attributes(&fight, &path, StartRequestSource::Captured(None)).unwrap();
    let mut runtime = ReplayBattle::new(
        battle::catalog::BattleCatalog::new(db),
        fight,
        battle::tooling::replay::RuntimeOptions {
            ex_attributes,
            sp_attributes,
            ..Default::default()
        },
    )
    .unwrap();
    runtime.start_round(None).unwrap();
    let generated = battle::tooling::start_reply(&runtime).round.unwrap();

    assert_eq!(generated.fight_step.len(), captured.fight_step.len());
    assert!(
        !captured
            .fight_step
            .iter()
            .any(|step| contains_act(step, 1163855066))
    );
    assert!(
        !generated
            .fight_step
            .iter()
            .any(|step| contains_act(step, 1163855066))
    );

    let expected = vec!["75680".to_owned(); 3];
    assert_eq!(
        real_damage_kill_values(&captured),
        (expected.clone(), expected.clone())
    );
    assert_eq!(
        real_damage_kill_values(&generated),
        (expected.clone(), expected)
    );
}

#[cfg(feature = "private-fixtures")]
#[test]
fn generated_round_ignores_captured_card_metadata() {
    const CAPTURE_ONLY_HEAT_ID: i64 = 2_147_483_647;

    fn tag_cards(value: &mut serde_json::Value) -> usize {
        match value {
            serde_json::Value::Array(values) => values.iter_mut().map(tag_cards).sum(),
            serde_json::Value::Object(fields) => {
                let tagged = usize::from(
                    fields.contains_key("uid")
                        && fields.contains_key("skillId")
                        && fields.contains_key("tempCard"),
                );
                if tagged != 0 {
                    fields.insert("heatId".to_owned(), serde_json::json!(CAPTURE_ONLY_HEAT_ID));
                }
                tagged + fields.values_mut().map(tag_cards).sum::<usize>()
            }
            _ => 0,
        }
    }

    fn contains_tagged_card(value: &serde_json::Value) -> bool {
        match value {
            serde_json::Value::Array(values) => values.iter().any(contains_tagged_card),
            serde_json::Value::Object(fields) => {
                fields.get("heatId").and_then(serde_json::Value::as_i64)
                    == Some(CAPTURE_ONLY_HEAT_ID)
                    || fields.values().any(contains_tagged_card)
            }
            _ => false,
        }
    }

    let db = init_config().unwrap();
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/battles/CardDriftAudit");
    let temporary = std::env::temp_dir().join(format!(
        "enigma-preview-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    fs::create_dir_all(&temporary).unwrap();
    for name in [
        "StartTowerBattleReply.json",
        "StartTowerBattleRequest.json",
        "BeginRoundRequest_1.json",
        "BeginRoundReply_1.json",
    ] {
        fs::copy(source.join(name), temporary.join(name)).unwrap();
    }

    let tagged = ["StartTowerBattleReply.json", "BeginRoundReply_1.json"]
        .into_iter()
        .map(|name| {
            let path = temporary.join(name);
            let mut captured: serde_json::Value =
                serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
            let tagged = tag_cards(&mut captured);
            fs::write(path, serde_json::to_vec(&captured).unwrap()).unwrap();
            tagged
        })
        .sum::<usize>();
    assert!(tagged > 0);

    let actual = replay_to_round(db, &temporary.join("BeginRoundReply_1.json")).unwrap();
    fs::remove_dir_all(temporary).unwrap();

    assert!(!contains_tagged_card(
        &serde_json::to_value(actual).unwrap()
    ));
}

#[cfg(feature = "private-fixtures")]
#[test]
fn reads_dungeon_and_tower_start_reply_envelopes() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/battles");

    let dungeon = read_start_reply(&fixtures.join("battle69/BeginRoundReply_1.json"));
    let tower = read_start_reply(&fixtures.join("battle74/BeginRoundReply_1.json"));

    assert!(dungeon.unwrap().get("fight").is_some());
    assert!(tower.unwrap().get("fight").is_some());
}

#[test]
fn each_battle_replays_once_through_its_latest_requested_round() {
    let inputs = [
        "a/BeginRoundReply_10.json",
        "b/begin_round_1.json",
        "a/BeginRoundReply_2.json",
    ]
    .map(PathBuf::from)
    .to_vec();

    let groups = battle_groups(inputs);

    assert_eq!(
        groups,
        vec![
            (
                PathBuf::from("a/BeginRoundReply_10.json"),
                vec![
                    (2, PathBuf::from("a/BeginRoundReply_2.json")),
                    (10, PathBuf::from("a/BeginRoundReply_10.json")),
                ],
            ),
            (
                PathBuf::from("b/begin_round_1.json"),
                vec![(1, PathBuf::from("b/begin_round_1.json"))],
            ),
        ]
    );
    let mut args = vec!["--resync".to_owned(), "a".to_owned()];
    assert!(take_flag(&mut args, "--resync"));
    assert_eq!(args, vec!["a".to_owned()]);
}

#[test]
fn a_missing_cloth_reply_drops_the_captured_history_for_good() {
    let round = |value| FightRound {
        cur_round: Some(value),
        ..Default::default()
    };
    let mut history = Some(vec![round(1)]);
    record_captured(&mut history, [Some(round(2))]);
    assert_eq!(history.as_ref().map(Vec::len), Some(2));
    record_captured(&mut history, [None, Some(round(3))]);
    record_captured(&mut history, [Some(round(4))]);
    assert_eq!(history, None);
}

#[test]
fn resolve_qte_ally_buff_choices_infers_capped_grant_from_next_buff_uid() {
    let db = init_config().unwrap();
    use battle::{
        catalog::BattleCatalog,
        tooling::replay::{FightWireSchema, QteAllyBuffChoice, RuntimeOptions},
    };
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam, HeroAttribute};

    let hero = |uid: i64, model_id: i32, pos: i32, passives: Vec<i32>| FightEntityInfo {
        uid: Some(uid),
        model_id: Some(model_id),
        team_type: Some(1),
        position: Some(pos),
        entity_type: Some(1),
        current_hp: Some(100_000),
        attr: Some(HeroAttribute {
            hp: Some(100_000),
            attack: Some(2_000),
            defense: Some(500),
            mdefense: Some(500),
            ..Default::default()
        }),
        passive_skill: passives,
        ..Default::default()
    };
    let qte_group = |active_id: i32| {
        db.fight_qte_skillgroup
            .iter()
            .find(|row| row.active_id == active_id)
            .map(|row| row.qte_goup_id)
    };
    let mut lilya = hero(10, 3155, 1, vec![31551140]);
    lilya.qte_skill_group = qte_group(31550151);
    let mut thirty_seven = hero(20, 3066, 2, vec![306621521]);
    thirty_seven.ex_skill_level = Some(2);
    thirty_seven.destiny_stone = Some(306601);
    thirty_seven.destiny_rank = Some(4);
    thirty_seven.qte_skill_group = qte_group(306621511);
    thirty_seven.buffs.push(BuffInfo {
        buff_id: Some(306600081),
        uid: Some(900),
        duration: Some(0),
        count: Some(2),
        from_uid: Some(20),
        layer: Some(2),
        ..Default::default()
    });
    let defender = FightEntityInfo {
        uid: Some(-1),
        model_id: Some(10001),
        team_type: Some(2),
        position: Some(1),
        entity_type: Some(2),
        current_hp: Some(5_000_000),
        attr: Some(HeroAttribute {
            hp: Some(5_000_000),
            attack: Some(100),
            defense: Some(100),
            mdefense: Some(100),
            ..Default::default()
        }),
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![lilya, thirty_seven],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![defender],
            ..Default::default()
        }),
        ..Default::default()
    };
    let mut runtime = ReplayBattle::new(
        BattleCatalog::new(db),
        fight,
        RuntimeOptions {
            wire_schema: FightWireSchema::V3_9,
            ..Default::default()
        },
    )
    .unwrap();
    runtime.start_round(None).unwrap();
    runtime.enter_qte_round().unwrap();
    assert!(runtime.buff_at_layer_limit(20, 306600081));

    let mut false_branch = runtime.clone();
    false_branch.seed_qte_ally_buff_choices([QteAllyBuffChoice {
        owner_uid: 20,
        buff_id: 306600081,
        granted: false,
    }]);
    let skill1_false = false_branch.use_qte_skill(10, -1).unwrap();
    let skill2_false = false_branch.use_qte_skill(20, -1).unwrap();

    let mut true_branch = runtime.clone();
    true_branch.seed_qte_ally_buff_choices([QteAllyBuffChoice {
        owner_uid: 20,
        buff_id: 306600081,
        granted: true,
    }]);
    let skill1_true = true_branch.use_qte_skill(10, -1).unwrap();
    let skill2_true = true_branch.use_qte_skill(20, -1).unwrap();

    assert_eq!(
        observed_qte_ally_buff_choices(&runtime, 10, &skill1_true),
        vec![QteAllyBuffChoice {
            owner_uid: 20,
            buff_id: 306600081,
            granted: false,
        }]
    );
    assert_eq!(
        first_buff_add_uid(&skill2_true),
        first_buff_add_uid(&skill2_false).map(|uid| uid + 1)
    );
    assert_eq!(
        resolve_qte_ally_buff_choices(
            &runtime,
            10,
            -1,
            &skill1_false,
            &[(20, -1, Some(&skill2_false))],
        ),
        vec![QteAllyBuffChoice {
            owner_uid: 20,
            buff_id: 306600081,
            granted: false,
        }]
    );
    assert_eq!(
        resolve_qte_ally_buff_choices(
            &runtime,
            10,
            -1,
            &skill1_true,
            &[(20, -1, Some(&skill2_true))],
        ),
        vec![QteAllyBuffChoice {
            owner_uid: 20,
            buff_id: 306600081,
            granted: true,
        }]
    );
}
