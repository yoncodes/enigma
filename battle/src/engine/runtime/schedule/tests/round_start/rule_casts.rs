use super::*;
use crate::engine::fight::rules::{ATTACKER_SIDE_UID, OwnedBattleSkill};

#[test]
fn battle_rule_cast_belongs_directly_to_round_start_settlement() {
    init_config();
    let battle_rule = 116385000;
    let first_assist_rule = 1152001;
    let second_assist_rule = 40140201;
    let hero_passive = 40;
    let fight = Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(10),
                team_type: Some(1),
                position: Some(1),
                current_hp: Some(100),
                passive_skill: vec![hero_passive],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    };
    let pool = TargetPool::from_fight(&fight);
    let mut managers = BattleManagers::seeded(&fight);
    let rule_skills = [first_assist_rule, battle_rule, second_assist_rule];
    managers
        .battle_rule
        .extend_owned_skills(rule_skills.map(|skill_id| OwnedBattleSkill {
            owner_uid: ATTACKER_SIDE_UID,
            skill_id,
        }));
    let mut catalog = SkillEffectCatalog::from_roots(config::configs::get(), rule_skills, []);
    let mut slot = SkillEffectSlot::new(
        ParsedBehavior::from_spec(BehaviorSpec::new(20002, "AddExPoint"), vec![1], Vec::new()),
        TargetRequest::self_only(),
    );
    slot.conditions = vec![ParsedCondition {
        opcode: 103,
        type_name: "None".to_owned(),
        kind: ParsedConditionKind::None(NoneMode::RoundStart),
        raw_args: Vec::new(),
    }];
    slot.compiled_route = ConditionRoute::compile(&slot.conditions, Default::default());
    catalog.insert(ParsedSkillEffect {
        skill_id: hero_passive,
        slots: vec![slot],
    });

    let round = settle_round_start(
        &mut managers,
        &pool,
        &catalog,
        &mut RoundDeterminism::default(),
        TargetContext::default(),
        &[],
    )
    .unwrap();

    let settlement = round
        .steps
        .frames
        .iter()
        .find(|frame| frame.owner == FrameOwner::RoundPhase(RoundPhase::RoundStartSettlement))
        .unwrap();
    fn cast(item: &FrameItem, scoped: bool) -> Option<(i64, i32, bool)> {
        let FrameItem::Child(frame) = item else {
            return None;
        };
        match frame.owner {
            FrameOwner::Skill {
                source_uid,
                skill_id,
                ..
            } => Some((source_uid, skill_id, scoped)),
            FrameOwner::SetupSide(SetupSide::Attacker) => {
                let [child] = frame.items.as_slice() else {
                    return None;
                };
                cast(child, true)
            }
            _ => None,
        }
    }
    let casts = settlement
        .items
        .iter()
        .filter_map(|item| cast(item, false))
        .collect::<Vec<_>>();
    assert_eq!(
        casts,
        [
            (10, hero_passive, true),
            (ATTACKER_SIDE_UID, first_assist_rule, true),
            (ATTACKER_SIDE_UID, battle_rule, false),
            (ATTACKER_SIDE_UID, second_assist_rule, true),
        ],
    );
    assert!(managers.buff.has_buff_id(10, 31440113));
    assert!(managers.buff.has_buff_id(10, 115200101));
    assert!(managers.buff.has_buff_id(10, 40140201));
    assert_eq!(managers.ex_point.get(10), 1);
}
