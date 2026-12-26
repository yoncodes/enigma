use super::*;
use crate::test_support::init_config;

#[test]
fn battle_nine_wave_one_resolves_its_configured_prompt() {
    init_config();
    let actions = wave_start_actions(config::configs::get(), 9_001_101, 1).unwrap();

    assert_eq!(
        crate::catalog::BattleCatalog::new(config::configs::get())
            .wave_start_actions(9_001_101, 1)
            .unwrap(),
        actions
    );

    assert_eq!(
        actions,
        vec![WaveStartAction {
            trigger_id: 330_102,
            action_id: 33_010_201,
            kind: TriggerActionKind::Prompt,
        }]
    );
}

#[test]
fn battle_nine_prompt_does_not_run_for_wave_two() {
    init_config();
    assert!(
        wave_start_actions(config::configs::get(), 9_001_101, 2)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn get_buff_triggers_load_configured_prompts_across_target_models_and_thresholds() {
    init_config();
    let db = config::configs::get();

    let white_tower = get_buff_triggers(db, 117_371_010).unwrap();
    assert_eq!(white_tower.len(), 5);
    assert_eq!(
        white_tower[0],
        GetBuffTrigger {
            trigger_id: 370_001,
            target_model: 117_371_010,
            buff_id: 117_371_014,
            required_layers: 1,
            limit: 1,
            limit_one_turn: 1,
            actions: vec![TriggerAction {
                action_id: 117_370_001,
                kind: TriggerActionKind::Prompt,
            }],
        }
    );

    let environment_trigger = get_buff_triggers(db, 301_005).unwrap();
    assert_eq!(
        environment_trigger,
        vec![GetBuffTrigger {
            trigger_id: 280_072,
            target_model: 0,
            buff_id: 110_500_111,
            required_layers: 1,
            limit: 0,
            limit_one_turn: 1,
            actions: vec![TriggerAction {
                action_id: 280_050,
                kind: TriggerActionKind::Prompt,
            }],
        }]
    );

    let fusion_triggers = get_buff_triggers(db, 9_130_109).unwrap();
    let two_stack = fusion_triggers
        .iter()
        .find(|trigger| trigger.trigger_id == 13_403)
        .expect("two-stack Fusion prompt trigger");
    assert_eq!(two_stack.buff_id, 2_130_014);
    assert_eq!(two_stack.required_layers, 2);
}

#[test]
fn battle_9000303_round_one_resolves_its_configured_prompt() {
    init_config();
    let actions = round_start_actions(config::configs::get(), 9_000_303, 1).unwrap();

    assert_eq!(
        crate::catalog::BattleCatalog::new(config::configs::get())
            .round_start_actions(9_000_303, 1)
            .unwrap(),
        actions
    );

    assert_eq!(
        actions,
        vec![RoundStartAction {
            trigger_id: 2_230_006,
            action_id: 223_000_601,
            kind: TriggerActionKind::Prompt,
        }]
    );

    assert!(
        round_start_actions(config::configs::get(), 9_000_303, 2)
            .unwrap()
            .is_empty()
    );
}
