use crate::engine::manager::{
    buff::{ActiveBuffFeature, BuffManager},
    hp::HpManager,
};

use super::{is_kind, registry::BuffActKind};

const FULL_CONVERSION_RATE: i32 = 1000;

pub fn supports(args: &[i32]) -> bool {
    matches!(args, [hp_permille] if (1..=1000).contains(hp_permille))
}

pub fn owner_conversion_rate(owner_uid: i64, buffs: &BuffManager, hp: &HpManager) -> i32 {
    let current = hp.current(owner_uid);
    let max = hp.max(owner_uid);
    if max <= 0 {
        return 0;
    }
    buffs
        .active_features(hp)
        .iter()
        .filter(|feature| feature.owner_uid == owner_uid && feature.owner_alive)
        .map(|feature| conversion_rate(feature, current, max))
        .sum()
}

fn conversion_rate(feature: &ActiveBuffFeature, current_hp: i32, max_hp: i32) -> i32 {
    if !is_kind(feature, BuffActKind::CritRateAlter) {
        return 0;
    }
    let [_, hp_permille] = feature.values.as_slice() else {
        return 0;
    };
    if i64::from(current_hp) * 1000 < i64::from(max_hp) * i64::from(*hp_permille) {
        FULL_CONVERSION_RATE
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use sonettobuf::{BuffInfo, Fight, FightEntityInfo, FightTeam};

    use super::*;

    fn fight_with_hp(current_hp: i32, max_hp: i32) -> Fight {
        Fight {
            attacker: Some(FightTeam {
                entitys: vec![FightEntityInfo {
                    uid: Some(10),
                    current_hp: Some(current_hp),
                    attr: Some(sonettobuf::HeroAttribute {
                        hp: Some(max_hp),
                        ..Default::default()
                    }),
                    buffs: vec![BuffInfo {
                        uid: Some(3),
                        buff_id: Some(30510147),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn supports_valid_permille_thresholds_only() {
        assert!(supports(&[500]));
        assert!(supports(&[1]));
        assert!(supports(&[1000]));
        assert!(!supports(&[]));
        assert!(!supports(&[0]));
        assert!(!supports(&[1001]));
        assert!(!supports(&[500, 1000]));
    }

    #[test]
    fn converts_excess_crit_only_when_owner_hp_is_below_threshold() {
        crate::test_support::init_config();

        let below = crate::engine::manager::BattleManagers::seeded(&fight_with_hp(499, 1000));
        assert_eq!(
            owner_conversion_rate(10, &below.buff, &below.hp),
            FULL_CONVERSION_RATE
        );

        let exact = crate::engine::manager::BattleManagers::seeded(&fight_with_hp(500, 1000));
        assert_eq!(owner_conversion_rate(10, &exact.buff, &exact.hp), 0);

        let above = crate::engine::manager::BattleManagers::seeded(&fight_with_hp(800, 1000));
        assert_eq!(owner_conversion_rate(10, &above.buff, &above.hp), 0);
    }
}
