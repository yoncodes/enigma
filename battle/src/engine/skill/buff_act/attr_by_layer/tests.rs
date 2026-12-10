use sonettobuf::{Fight, FightEntityInfo, FightTeam};

use super::*;
use crate::engine::{
    damage::DamageKind,
    manager::{
        BattleManagers,
        buff::BuffGrant,
        hp::{DamageEffectKind, HpCommand, HpDamage, HurtInfoData},
    },
    runtime::{determinism::RoundDeterminism, drain::run_command_group},
    skill::{
        effect::catalog,
        rule::{CommandOrigin, DefinitionKey, RuleDomain},
        target::{TargetContext, TargetPool},
    },
};

const PINPOINTED: i32 = 30970111;
const RANK_TWO_CARD: i32 = 30650222;
const RANK_THREE_CARD: i32 = 370001002;
const RANKLESS_ULTIMATE: i32 = 30950135;

#[test]
fn pinpointed_attributes_scale_with_each_stack_beyond_the_first() {
    crate::test_support::init_config();
    let raw = ["204,206", "-150,-150", "-20,-20", "1,2,3,4"].map(str::to_owned);
    let values = std::iter::once(808)
        .chain(parse(&raw).unwrap())
        .collect::<Vec<_>>();
    assert!(supports(&values[1..]));

    for attr in [AttrId::CriticalDef, AttrId::DmgTakenReduction] {
        assert_eq!(attribute_delta(&values, 1, attr), -150);
        assert_eq!(attribute_delta(&values, 5, attr), -230);
    }
    assert_eq!(attribute_delta(&values, 5, AttrId::CriticalResistRate), 0);
}

struct Battle {
    managers: BattleManagers,
    pool: TargetPool,
    buff_uid: i64,
}

impl Battle {
    fn new() -> Self {
        let entity = |uid| FightEntityInfo {
            uid: Some(uid),
            current_hp: Some(1000),
            ..Default::default()
        };
        let fight = Fight {
            version: Some(7),
            attacker: Some(FightTeam {
                entitys: vec![entity(1), entity(2)],
                ..Default::default()
            }),
            defender: Some(FightTeam {
                entitys: vec![entity(-1)],
                ..Default::default()
            }),
            ..Default::default()
        };
        let mut managers = BattleManagers::seeded(&fight);
        let added = managers
            .execute_buff(BuffCommand::Grant(BuffGrant {
                origin: origin(),
                source_uid: 1,
                target_uid: -1,
                buff_id: PINPOINTED,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            }))
            .unwrap()
            .change
            .added
            .unwrap();
        Self {
            managers,
            pool: TargetPool::from_fight(&fight),
            buff_uid: added.buff.uid.unwrap(),
        }
    }

    fn snapshot(&self) -> sonettobuf::BuffInfo {
        self.managers.buff.snapshot(-1, self.buff_uid).unwrap()
    }

    fn hit(&mut self, skill_id: i32, damage_from: HurtDamageFromType) {
        run_command_group(
            &mut self.managers,
            &self.pool,
            catalog::global(),
            &mut RoundDeterminism::default(),
            TargetContext::default(),
            [RuleOp::Command(BattleCommand::Hp(HpCommand::Damage(
                HpDamage {
                    origin: origin(),
                    source_uid: 2,
                    target_uid: -1,
                    amount: 1,
                    config_effect: -1,
                    effect_kind: DamageEffectKind::Normal,
                    typed_attack: Some(DamageKind::Reality),
                    assassinate: false,
                    ignore_riposte: false,
                    hurt: HurtInfoData {
                        from_uid: 2,
                        is_crit: false,
                        career_restraint: false,
                        reduce_hp: 0,
                        effect_id: skill_id,
                        skill_id,
                        damage_from,
                        buff_act_id: 0,
                        buff_uid: 0,
                        hurt_effect_type: 0,
                        display_amount: None,
                    },
                    leech: None,
                },
            )))],
        )
        .unwrap();
    }
}

fn origin() -> CommandOrigin {
    CommandOrigin {
        domain: RuleDomain::Behavior,
        key: DefinitionKey::new(1, "AddBuff"),
    }
}

#[test]
fn rank_two_incantation_hit_adds_three_stacks_without_refreshing_duration() {
    crate::test_support::init_config();
    let mut battle = Battle::new();
    let before = battle.snapshot();
    assert_eq!(before.layer, Some(1));

    battle.hit(RANK_TWO_CARD, HurtDamageFromType::Skill);

    let after = battle.snapshot();
    assert_eq!(after.layer, Some(4));
    assert_eq!(after.duration, before.duration);
    assert_eq!(
        battle
            .managers
            .buff
            .attribute_delta(-1, AttrId::DmgTakenReduction),
        -210
    );
}

#[test]
fn rankless_ultimate_hit_adds_one_stack() {
    crate::test_support::init_config();
    let mut battle = Battle::new();

    battle.hit(RANKLESS_ULTIMATE, HurtDamageFromType::Skill);

    assert_eq!(battle.snapshot().layer, Some(2));
}

#[test]
fn stack_gain_stops_at_the_configured_layer_cap() {
    crate::test_support::init_config();
    let mut battle = Battle::new();
    battle
        .managers
        .execute_buff(BuffCommand::SetAmount(BuffSetAmount {
            origin: origin(),
            target_uid: -1,
            buff_uid: battle.buff_uid,
            amount: BuffAmount::Layer(14),
        }))
        .unwrap();

    battle.hit(RANK_THREE_CARD, HurtDamageFromType::Skill);

    assert_eq!(battle.snapshot().layer, Some(15));
}

#[test]
fn pinpointed_marks_attributes_on_add_but_not_on_stack_gain() {
    use sonettobuf::effect_type_enum::EffectType;

    crate::test_support::init_config();
    let mut managers = Battle::new().managers;
    let added = managers
        .execute_buff(BuffCommand::Grant(BuffGrant {
            origin: origin(),
            source_uid: 1,
            target_uid: 2,
            buff_id: PINPOINTED,
            amount: None,
            occurrences: 1,
            child_uid_reservations: 0,
        }))
        .unwrap()
        .change
        .added
        .unwrap();
    assert_eq!(
        added
            .markers
            .iter()
            .map(|marker| marker.effect_type)
            .collect::<Vec<_>>(),
        [EffectType::Attr as i32, EffectType::Monsterlabelbuff as i32]
    );

    let gained = managers
        .execute_buff(BuffCommand::SetAmount(BuffSetAmount {
            origin: origin(),
            target_uid: 2,
            buff_uid: added.buff.uid.unwrap(),
            amount: BuffAmount::Layer(4),
        }))
        .unwrap();
    assert!(!gained.refresh_wire.is_empty());
    assert!(
        gained
            .refresh_wire
            .iter()
            .all(|wire| wire.markers.is_empty())
    );
}

#[test]
fn nested_skill_effect_hit_adds_no_stacks() {
    crate::test_support::init_config();
    let mut battle = Battle::new();

    battle.hit(RANK_TWO_CARD, HurtDamageFromType::SkillEffect);

    assert_eq!(battle.snapshot().layer, Some(1));
}
