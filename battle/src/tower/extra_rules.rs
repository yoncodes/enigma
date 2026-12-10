use std::fmt;

use crate::{
    catalog::BattleCatalog,
    engine::fight::rules::{ATTACKER_SIDE_UID, OwnedBattleSkill, Side, roster_passives},
};

#[derive(Debug, PartialEq, Eq)]
pub enum TowerRuleError {
    Malformed(String),
    UnsupportedKind(i32),
    MissingDefenders,
}

impl fmt::Display for TowerRuleError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Malformed(rule) => write!(f, "malformed tower extra rule {rule:?}"),
            Self::UnsupportedKind(kind) => write!(f, "unsupported tower extra-rule kind {kind}"),
            Self::MissingDefenders => f.write_str("tower fight has no defender team"),
        }
    }
}

impl std::error::Error for TowerRuleError {}

#[derive(Default)]
pub struct ExtraRules {
    pub(crate) side_skills: Vec<OwnedBattleSkill>,
    pub(crate) defender_passives: Vec<i32>,
}

impl ExtraRules {
    pub(super) fn parse<'a>(values: impl Iterator<Item = &'a str>) -> Result<Self, TowerRuleError> {
        let mut rules = Self::default();
        for value in values
            .flat_map(|value| value.split('|'))
            .filter(|value| !value.is_empty())
        {
            let (kind, skill_id) = value
                .split_once('#')
                .and_then(|(kind, skill)| {
                    Some((kind.parse::<i32>().ok()?, skill.parse::<i32>().ok()?))
                })
                .ok_or_else(|| TowerRuleError::Malformed(value.to_owned()))?;
            match kind {
                1 => {
                    let skill = OwnedBattleSkill {
                        owner_uid: ATTACKER_SIDE_UID,
                        skill_id,
                    };
                    if !rules.side_skills.contains(&skill) {
                        rules.side_skills.push(skill);
                    }
                }
                2 => {
                    if !rules.defender_passives.contains(&skill_id) {
                        rules.defender_passives.push(skill_id);
                    }
                }
                _ => return Err(TowerRuleError::UnsupportedKind(kind)),
            }
        }
        Ok(rules)
    }

    pub(super) fn apply_defenders(
        &self,
        catalog: BattleCatalog,
        fight: &mut sonettobuf::Fight,
    ) -> Result<(), TowerRuleError> {
        if self.defender_passives.is_empty() {
            return Ok(());
        }
        let rules = catalog.battle_rules(fight);
        let defender = fight
            .defender
            .as_mut()
            .ok_or(TowerRuleError::MissingDefenders)?;
        for entity in defender.entitys.iter_mut().chain(&mut defender.sub_entitys) {
            let prefix = entity
                .passive_skill
                .iter()
                .copied()
                .zip(roster_passives(&rules, Side::Defender))
                .take_while(|(held, configured)| held == configured)
                .count();
            let extras = self
                .defender_passives
                .iter()
                .copied()
                .filter(|skill| !entity.passive_skill.contains(skill))
                .collect::<Vec<_>>();
            entity.passive_skill.splice(prefix..prefix, extras);
        }
        for entity in &mut defender.sp_entitys {
            for &skill in &self.defender_passives {
                if !entity.passive_skill.contains(&skill) {
                    entity.passive_skill.push(skill);
                }
            }
        }
        Ok(())
    }
}
