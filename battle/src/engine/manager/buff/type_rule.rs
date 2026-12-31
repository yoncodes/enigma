use super::{BuffDefinition, feature::ResolvedBuffFeature};
use crate::engine::skill::buff_act::registry::BuffActKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BuffTypeRule {
    /// Rejects grants of these buff types while held.
    Refuse(&'static [i32]),
    /// A grant replaces a held buff of the same type, whichever rank it is.
    ReplaceRank,
    SeparateAttributeGrants,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SingleGrantRule {
    MissingPrecast,
    Attribute,
}

macro_rules! buff_type_rules {
    ($($(#[doc = $doc:literal])* $type_id:literal => $rule:expr;)*) => {
        pub(super) fn rule(type_id: i32) -> Option<BuffTypeRule> {
            match type_id {
                $($type_id => Some($rule),)*
                _ => None,
            }
        }

        #[cfg(test)]
        const TYPE_IDS: &[i32] = &[$($type_id),*];

        #[cfg(test)]
        const TYPE_DOCS: &[(i32, &[&str])] = &[$(($type_id, &[$($doc),*])),*];
    };
}

buff_type_rules! {
    /// Rule 2006 / skill 70020 (Overload): "After the caster casts an Ultimate, Ultimate Might -10%."
    998 => BuffTypeRule::SeparateAttributeGrants;
    /// Tower talent nodes each grant skill 1259001: "Allies gain Ultimate Might +6%."
    1000 => BuffTypeRule::SeparateAttributeGrants;
    /// Skill 2339: "Whenever taking DMG, DMG Taken Reduction -5%, stacking up to 10 times."
    2000 => BuffTypeRule::SeparateAttributeGrants;
    /// J ultimate: "does not gain [Burn] stacks from this attack".
    30940191 => BuffTypeRule::Refuse(&[4150001]);
    /// Refuse Absolute Defense: "Gains immunity to [Absolute Mental Defense] and [Absolute Reality Defense]."
    8092 => BuffTypeRule::Refuse(&[1026, 1027]);
    /// Refuse Chorus (buff 30485, granted by skill effects 30483/30484): "Refuse Chorus Stack 1 time."
    8304 => BuffTypeRule::Refuse(&[8111]);
    /// Doctrine: "Cannot gain [Assertiveness]."
    31210132 => BuffTypeRule::Refuse(&[31210131]);
    /// Spirit Form (buff 523005101, skill 523005101): "Immune to [Bleed], [Corrode], [Poison], [Burn], and [Pollution]."
    523005101 => BuffTypeRule::Refuse(&[6002, 6003, 6004, 3120001, 4150001]);
    /// Rhiannon Babble-Gabble: ATK +12/13/14% for 3 rounds, one copy across ranks.
    31460111 => BuffTypeRule::ReplaceRank;
    /// Rhiannon Sneaky-Peeky: Max HP +12/13/14% for 3 rounds, one copy across ranks.
    31460121 => BuffTypeRule::ReplaceRank;
    /// Lucy Pragmatist state (buffs 30860201..30860204): 3-round state, one active variant across ranks.
    30860201 => BuffTypeRule::ReplaceRank;
    /// Lingering Glow Enhancement (skill 116400003, buffs 116400010..116400013): Incantation Might +10/20/30/45% for 1 round, only the highest applicable tier takes effect.
    116400010 => BuffTypeRule::ReplaceRank;
    /// Lorentz Butterfly Chaos Criteria / The Igniting Wingbeat (buffs 31390121..31390124): "Before attacking, inflicts 1 stack of [Burn] on the target" for 2/3/3/4 rounds, one active copy across ranks.
    31390121 => BuffTypeRule::ReplaceRank;
}

pub(super) fn refuses(holder_type: i32, incoming_type: i32) -> bool {
    matches!(rule(holder_type), Some(BuffTypeRule::Refuse(types)) if types.contains(&incoming_type))
}

pub(super) fn replaces_rank(type_id: i32) -> bool {
    rule(type_id) == Some(BuffTypeRule::ReplaceRank)
}

pub(super) fn single_grant_rule(definition: &BuffDefinition) -> Option<SingleGrantRule> {
    let features = definition.features();
    if features.iter().any(|feature| {
        feature.kind == Some(BuffActKind::AddCardByNoCard) && feature.arguments_supported
    }) {
        return Some(SingleGrantRule::MissingPrecast);
    }

    (rule(definition.effective_type_id()) == Some(BuffTypeRule::SeparateAttributeGrants)
        && !features.is_empty()
        && features.iter().all(is_separate_attribute_feature))
    .then_some(SingleGrantRule::Attribute)
}

fn is_separate_attribute_feature(feature: &ResolvedBuffFeature) -> bool {
    feature.arguments_supported
        && match feature.kind {
            Some(BuffActKind::Attr) => feature.effect_time == 0,
            Some(BuffActKind::CareerRatioFix) => true,
            _ => false,
        }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_rule_states_its_description_evidence() {
        const UNPROVEN_MARKERS: &[&str] = &[
            "no description",
            "needs evidence",
            "name-only",
            "capture-observed",
            "inferred",
            "todo",
            "unknown",
        ];
        for (type_id, docs) in TYPE_DOCS {
            let combined = docs
                .iter()
                .map(|doc| doc.trim())
                .filter(|doc| !doc.is_empty())
                .collect::<Vec<_>>()
                .join(" ");
            assert!(
                !combined.is_empty(),
                "rule key {type_id} has no description evidence"
            );
            let lower = combined.to_ascii_lowercase();
            for marker in UNPROVEN_MARKERS {
                assert!(
                    !lower.contains(marker),
                    "rule key {type_id} contains unproven evidence marker {marker:?}: {combined}"
                );
            }
        }
    }

    #[test]
    fn every_rule_names_configured_buff_types() {
        crate::test_support::init_config();
        let types = &crate::test_support::game_data().skill_bufftype;
        for &type_id in TYPE_IDS {
            assert!(types.get(type_id).is_some(), "rule key {type_id}");
            let Some(rule) = rule(type_id) else {
                panic!("rule key {type_id} has no rule");
            };
            let BuffTypeRule::Refuse(refused) = rule else {
                continue;
            };
            for &refused in refused {
                assert!(types.get(refused).is_some(), "{type_id} refuses {refused}");
            }
        }
    }

    #[test]
    fn igniting_wingbeat_replaces_across_ranks() {
        crate::test_support::init_config();
        assert!(replaces_rank(31390121));
        for buff_id in [31390121, 31390122, 31390123, 31390124] {
            let policy = super::super::BuffPolicy::try_for_buff_id(buff_id).expect("policy");
            assert_eq!(
                policy.match_existing,
                super::super::ExistingBuffMatch::SameType
            );
            assert_eq!(
                policy.on_duplicate,
                super::super::DuplicateGrant::ReplaceExisting
            );
        }
    }

    #[test]
    fn buff_type_116400010_replaces_across_ranks() {
        crate::test_support::init_config();
        assert!(replaces_rank(116400010));
        for buff_id in [116400010, 116400011, 116400012, 116400013] {
            let policy = super::super::BuffPolicy::try_for_buff_id(buff_id).expect("policy");
            assert_eq!(
                policy.match_existing,
                super::super::ExistingBuffMatch::SameType
            );
            assert_eq!(
                policy.on_duplicate,
                super::super::DuplicateGrant::ReplaceExisting
            );
        }
    }

    #[test]
    fn spirit_form_refuses_configured_dot_buff_types() {
        for refused in [6002, 6003, 6004, 3120001, 4150001] {
            assert!(
                refuses(523005101, refused),
                "expected refusal for {refused}"
            );
        }
        assert!(!refuses(523005101, 2001));
    }

    #[test]
    fn career_ratio_fix_type_1000_buffs_grant_separate_copies() {
        crate::test_support::init_config();
        for buff_id in [12720000, 23300005] {
            let definition = BuffDefinition::get(buff_id).expect("buff definition");
            assert_eq!(
                single_grant_rule(&definition),
                Some(SingleGrantRule::Attribute),
                "expected SeparateAttributeGrants for buff {buff_id}"
            );
        }

        let mut manager = super::super::BuffManager::default();
        let hp = crate::engine::manager::hp::HpManager::default();
        let grant = || {
            super::super::BuffCommand::Grant(super::super::BuffGrant {
                origin: crate::engine::skill::rule::CommandOrigin {
                    domain: crate::engine::skill::rule::RuleDomain::Behavior,
                    key: crate::engine::skill::rule::DefinitionKey::new(1, "AddBuff"),
                },
                source_uid: -2,
                target_uid: -2,
                buff_id: 12720000,
                amount: None,
                occurrences: 1,
                child_uid_reservations: 0,
            })
        };
        let first = manager.execute(&hp, grant()).expect("first 12720000 grant");
        let second = manager
            .execute(&hp, grant())
            .expect("second 12720000 grant");
        assert!(first.change.added.is_some());
        assert!(second.change.added.is_some());
        assert!(
            second.change.removed.is_empty(),
            "re-granting 12720000 must keep the existing copy without BUFFDEL"
        );
        assert_eq!(manager.active_for(-2).count(), 2);
    }
}
