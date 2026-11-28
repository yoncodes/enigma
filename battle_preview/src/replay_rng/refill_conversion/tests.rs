use super::*;
use sonettobuf::{CardInfo, Fight, FightEntityInfo, FightTeam};

#[test]
fn import_does_not_guess_the_source_after_unobserved_hand_changes() {
    crate::init_test_config();
    let combatant = |uid, skill_group1, skill_group2| FightEntityInfo {
        uid: Some(uid),
        current_hp: Some(100_000),
        skill_group1,
        skill_group2,
        ..Default::default()
    };
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                combatant(10, vec![31370114, 31370115], vec![31370181, 31370182]),
                combatant(11, vec![31050121, 31050122], vec![]),
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![combatant(-1, vec![], vec![])],
            ..Default::default()
        }),
        ..Default::default()
    };
    let runtime = ReplayBattle::new(
        battle::catalog::BattleCatalog::new(config::configs::get()),
        fight,
        Default::default(),
    )
    .unwrap();
    let effect = |kind: EffectType| ActEffect {
        effect_type: Some(kind as i32),
        ..Default::default()
    };
    let card = |uid, skill_id| CardInfo {
        uid: Some(uid),
        skill_id: Some(skill_id),
        ..Default::default()
    };
    let step = |act_effect| FightStep {
        act_type: Some(ActType::Effect as i32),
        act_effect,
        ..Default::default()
    };
    let mut round = FightRound {
        team_a_cards2: vec![card(10, 31370181), card(10, 31370114)],
        fight_step: vec![
            step(vec![
                effect(EffectType::Roundend),
                effect(EffectType::Smallroundend),
                effect(EffectType::Dealcard2),
            ]),
            step(vec![ActEffect {
                team_type: Some(1),
                ..effect(EffectType::Carddecknum)
            }]),
            step(vec![ActEffect {
                target_id: Some(11),
                effect_num: Some(1),
                config_effect: Some(0),
                buff_act_id: Some(0),
                reserve_id: Some(0),
                team_type: Some(1),
                card_info: Some(card(11, 31050121)),
                ..effect(EffectType::Cardaconvertcardb)
            }]),
        ],
        ..Default::default()
    };
    let imported = choices(&runtime, &round);
    assert_eq!(imported.len(), 1);
    assert_eq!(imported[0].source.composed_skill_id, 31370181);

    let mut removed = round.clone();
    removed.fight_step[1].act_effect.insert(
        0,
        ActEffect {
            reserve_str: Some("1".to_owned()),
            ..effect(EffectType::Cardremove)
        },
    );
    round.before_cards2 = vec![card(11, 31050121); 2];
    round.fight_step[2].act_effect[0].effect_num = Some(2);
    assert_eq!(
        [
            choices(&runtime, &removed).len(),
            choices(&runtime, &round).len(),
        ],
        [0, 0],
        "neither the unobserved removal nor the unobserved initial merge proves a source"
    );
}
