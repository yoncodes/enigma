use super::*;

#[test]
fn healing_modifiers_settle_before_the_final_multiplier() {
    let mut managers = BattleManagers::default();

    assert_eq!(
        modified_fraction(
            733,
            1,
            10,
            11,
            &managers,
            super::super::critical::CriticalHealMultiplier::IDENTITY,
        ),
        733
    );
    let boosted = super::super::critical::CriticalHealMultiplier::from_permille(1_200);
    assert_eq!(modified_fraction(733, 1, 10, 11, &managers, boosted), 879);

    managers.attribute.override_sp(
        10,
        &sonettobuf::HeroSpAttribute {
            heal: Some(1),
            ..Default::default()
        },
    );
    assert_eq!(modified_fraction(733, 1, 10, 11, &managers, boosted), 879);
}

#[test]
fn healing_done_includes_the_max_hp_derived_bonus() {
    crate::test_support::init_config();
    let managers = BattleManagers::seeded(&sonettobuf::Fight {
        attacker: Some(sonettobuf::FightTeam {
            entitys: vec![sonettobuf::FightEntityInfo {
                uid: Some(1),
                current_hp: Some(10_000),
                attr: Some(sonettobuf::HeroAttribute {
                    hp: Some(10_000),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                buffs: vec![sonettobuf::BuffInfo {
                    uid: Some(2),
                    buff_id: Some(30870302),
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    });

    assert_eq!(modified(1_000, 1, 1, &managers, &[]), 1_700);
}

#[test]
fn leech_applies_healing_taken_modifiers() {
    crate::test_support::init_config();
    let seeded = |buffs: Vec<sonettobuf::BuffInfo>| {
        let mut managers = BattleManagers::seeded(&sonettobuf::Fight {
            attacker: Some(sonettobuf::FightTeam {
                entitys: vec![sonettobuf::FightEntityInfo {
                    uid: Some(1),
                    current_hp: Some(10_000),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(10_000),
                        ..Default::default()
                    }),
                    buffs,
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        });
        managers.attribute.override_sp(
            1,
            &sonettobuf::HeroSpAttribute {
                absorb: Some(150),
                ..Default::default()
            },
        );
        managers
    };

    let unburned = seeded(Vec::new());
    assert_eq!(super::super::leech_amount(&unburned, 1, 350_898, 0), 52_634);

    let burned = seeded(vec![sonettobuf::BuffInfo {
        uid: Some(2),
        buff_id: Some(4150001),
        count: Some(1),
        layer: Some(5),
        ..Default::default()
    }]);
    assert_eq!(super::super::leech_amount(&burned, 1, 350_898, 0), 44_738);
}
