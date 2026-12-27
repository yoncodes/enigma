use super::*;

mod shared_damage;
mod state_and_resources;

fn shared_damage_reaction_fight() -> Fight {
    let entity = |position, uid, passive_skill, buffs| FightEntityInfo {
        uid: Some(uid),
        position: Some(position),
        team_type: Some(1),
        current_hp: Some(10_000),
        attr: Some(HeroAttribute {
            hp: Some(10_000),
            ..Default::default()
        }),
        passive_skill,
        buffs,
        ..Default::default()
    };
    let share_buff = |uid| BuffInfo {
        uid: Some(uid),
        buff_id: Some(31090121),
        from_uid: Some(13),
        layer: Some(3),
        ..Default::default()
    };
    Fight {
        version: Some(7),
        attacker: Some(FightTeam {
            entitys: vec![
                FightEntityInfo {
                    current_hp: Some(2_000),
                    ..entity(1, 10, vec![312301533], vec![share_buff(50)])
                },
                entity(2, 11, Vec::new(), vec![share_buff(51)]),
                entity(3, 12, Vec::new(), vec![share_buff(52)]),
                FightEntityInfo {
                    equips: vec![sonettobuf::EquipRecord {
                        equip_id: Some(1541),
                        refine_lv: Some(1),
                        ..Default::default()
                    }],
                    ..entity(4, 13, vec![434111], vec![share_buff(53)])
                },
            ],
            ..Default::default()
        }),
        defender: Some(FightTeam {
            entitys: vec![FightEntityInfo {
                uid: Some(-1),
                position: Some(1),
                team_type: Some(2),
                current_hp: Some(10_000),
                attr: Some(HeroAttribute {
                    hp: Some(10_000),
                    attack: Some(1_000),
                    ..Default::default()
                }),
                skill_group1: vec![109380001, 1],
                passive_skill: vec![109380006],
                power_infos: vec![
                    PowerInfo {
                        power_id: Some(9),
                        num: Some(0),
                        max: Some(4),
                    },
                    PowerInfo {
                        power_id: Some(10),
                        num: Some(100),
                        max: Some(100),
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        }),
        ..Default::default()
    }
}

fn collect_reaction_order_skills(step: &sonettobuf::FightStep, skills: &mut Vec<i32>) {
    if let Some(skill_id @ (434111 | 109380006 | 312301533)) = step.act_id {
        skills.push(skill_id);
    }
    for effect in &step.act_effect {
        if let Some(child) = effect.fight_step.as_ref() {
            collect_reaction_order_skills(child, skills);
        }
    }
}
