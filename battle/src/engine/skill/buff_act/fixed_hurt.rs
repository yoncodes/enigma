use crate::engine::diagnostics::{self, TraceArea};
use crate::engine::manager::{
    buff::{ActiveBuffFeature, BuffManager},
    hp::{HpCommand, HpManager},
};

use super::{is_kind, registry::BuffActKind};

pub fn amount(buffs: &BuffManager, hp: &HpManager, owner_uid: i64) -> Option<i32> {
    buffs
        .active_features(hp)
        .iter()
        .find_map(|feature| amount_from_feature(feature, owner_uid))
}

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [amount] if *amount >= 0)
}

pub fn resolve_command(buffs: &BuffManager, hp: &HpManager, mut command: HpCommand) -> HpCommand {
    let damage = match &mut command {
        HpCommand::Damage(damage)
        | HpCommand::MergedDotDamage { damage, .. }
        | HpCommand::PreCappedMultiHitDamage(damage) => Some((
            damage.target_uid,
            &mut damage.amount,
            damage.leech.as_mut(),
            Some(&mut damage.hurt),
        )),
        HpCommand::Lose(loss)
        | HpCommand::MergedDotLoss { loss, .. }
        | HpCommand::DeadlyPoisonLoss { loss, .. }
            if loss.hurt.is_some() =>
        {
            Some((loss.target_uid, &mut loss.amount, None, loss.hurt.as_mut()))
        }
        _ => None,
    };
    if let Some((target_uid, damage, leech, hurt)) = damage
        && *damage > 0
        && let Some(amount) = amount(buffs, hp, target_uid)
    {
        if diagnostics::enabled(TraceArea::Damage) {
            eprintln!(
                "fixed hurt target={} input={} output={amount}",
                target_uid, *damage
            );
        }
        *damage = amount;
        if let Some(leech) = leech {
            leech.hit_amount = amount;
        }
        if let Some(hurt) = hurt
            && hurt.display_amount.is_some()
        {
            hurt.display_amount = Some(amount);
        }
    }
    command
}

fn amount_from_feature(feature: &ActiveBuffFeature, owner_uid: i64) -> Option<i32> {
    (feature.owner_uid == owner_uid && is_kind(feature, BuffActKind::FixedHurt))
        .then_some(feature.values.as_slice())
        .and_then(|values| match values {
            [_, amount] if *amount >= 0 => Some(*amount),
            _ => None,
        })
}

#[cfg(test)]
mod tests {
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

    use super::resolve_command;
    use crate::engine::{
        manager::{
            BattleManagers,
            hp::{HpCommand, HpLoss, HurtDamageFromType, HurtInfoData},
        },
        skill::rule::{CommandOrigin, DefinitionKey, RuleDomain},
    };

    #[test]
    fn fixed_hurt_updates_populated_display_amount_on_merged_dot_loss() {
        crate::test_support::init_config();
        let fight = Fight {
            version: Some(7),
            defender: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(-7),
                    team_type: Some(2),
                    current_hp: Some(100),
                    buffs: vec![BuffInfo {
                        uid: Some(10),
                        buff_id: Some(512011202),
                        from_uid: Some(-7),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        };
        let managers = BattleManagers::seeded(&fight);
        let resolved = resolve_command(
            &managers.buff,
            &managers.hp,
            HpCommand::MergedDotLoss {
                loss: HpLoss {
                    origin: CommandOrigin {
                        domain: RuleDomain::Behavior,
                        key: DefinitionKey::new(60073, "SettleDotAndCostDotDuration"),
                    },
                    source_uid: 10,
                    target_uid: -7,
                    amount: 1015,
                    config_effect: 60073,
                    hurt: Some(HurtInfoData {
                        from_uid: 10,
                        is_crit: true,
                        career_restraint: false,
                        reduce_hp: 0,
                        effect_id: 30980151,
                        skill_id: 30980151,
                        damage_from: HurtDamageFromType::SkillEffect,
                        buff_act_id: 0,
                        buff_uid: 0,
                        hurt_effect_type: 131,
                        display_amount: Some(1015),
                    }),
                },
                merge_group: 16,
            },
        );
        let HpCommand::MergedDotLoss { loss, .. } = resolved else {
            panic!("expected MergedDotLoss");
        };
        assert_eq!(loss.amount, 1);
        assert_eq!(loss.hurt.unwrap().display_amount, Some(1));
    }
}
