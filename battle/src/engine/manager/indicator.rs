use std::collections::HashMap;

use crate::engine::skill::rule::output::EffectMarker;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
enum IndicatorOperation {
    Add = 60016,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i32)]
pub enum IndicatorId {
    BossRushScore = 4,
    ZongMaoTechniqueScore = 6,
    Rouge2Boss = 168,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndicatorCommand {
    pub indicator_id: i32,
    pub amount: i32,
    pub config_effect: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IndicatorClearCommand {
    pub indicator_id: i32,
    pub config_effect: i32,
}

#[derive(Debug, Clone, Default)]
pub struct IndicatorManager {
    damage_targets: HashMap<i64, i32>,
    totals: HashMap<i32, i64>,
    activity_score: i64,
}

impl IndicatorManager {
    pub fn add(&mut self, command: IndicatorCommand) -> Option<EffectMarker> {
        if command.indicator_id <= 0 || command.amount == 0 {
            return None;
        }
        let total = self.totals.entry(command.indicator_id).or_default();
        *total = total.saturating_add(i64::from(command.amount));
        let effect_num = match command.indicator_id {
            id if id == IndicatorId::BossRushScore as i32
                || id == IndicatorId::ZongMaoTechniqueScore as i32
                || id == IndicatorId::Rouge2Boss as i32 =>
            {
                command.amount
            }
            _ => (*total).clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32,
        };
        self.activity_score = self
            .activity_score
            .saturating_add(i64::from(command.amount));
        Some(
            EffectMarker::new(
                i64::from(command.indicator_id),
                sonettobuf::effect_type_enum::EffectType::Indicatorchange as i32,
                effect_num,
                command.config_effect,
            )
            .with_effect_num1(1),
        )
    }

    pub fn clear(&mut self, command: IndicatorClearCommand) -> Option<EffectMarker> {
        (command.indicator_id > 0).then(|| {
            self.totals.remove(&command.indicator_id);
            EffectMarker::new(
                i64::from(command.indicator_id),
                sonettobuf::effect_type_enum::EffectType::Indicatorchange as i32,
                0,
                command.config_effect,
            )
        })
    }

    pub fn track_damage(&mut self, indicator_id: IndicatorId, target_uid: i64) {
        self.damage_targets.insert(target_uid, indicator_id as i32);
    }

    pub fn record_damage(&mut self, target_uid: i64, amount: i32) -> Option<EffectMarker> {
        let indicator_id = *self.damage_targets.get(&target_uid)?;
        let amount = amount.max(0);
        if amount == 0 {
            return None;
        }
        *self.totals.entry(indicator_id).or_default() += i64::from(amount);
        self.activity_score = self.activity_score.saturating_add(i64::from(amount));
        Some(
            EffectMarker::new(
                i64::from(indicator_id),
                sonettobuf::effect_type_enum::EffectType::Indicatorchange as i32,
                amount,
                IndicatorOperation::Add as i32,
            )
            .with_effect_num1(0),
        )
    }

    pub fn total(&self, indicator_id: IndicatorId) -> i32 {
        self.value(indicator_id as i32)
    }

    pub fn value(&self, indicator_id: i32) -> i32 {
        self.totals
            .get(&indicator_id)
            .copied()
            .unwrap_or_default()
            .clamp(0, i64::from(i32::MAX)) as i32
    }

    pub fn activity_score(&self) -> i32 {
        self.activity_score.clamp(0, i64::from(i32::MAX)) as i32
    }

    pub fn sync_fight(&self, fight: &mut sonettobuf::Fight) {
        let Some(attacker) = fight.attacker.as_mut() else {
            return;
        };
        let mut entries: Vec<(i32, i32)> = self
            .totals
            .iter()
            .filter_map(|(&id, &total)| {
                (id > 0).then_some((id, total.clamp(0, i64::from(i32::MAX)) as i32))
            })
            .collect();
        entries.sort_by_key(|&(id, _)| id);
        attacker.indicators = entries
            .into_iter()
            .map(|(id, num)| sonettobuf::IndicatorInfo {
                inticator_id: Some(id),
                num: Some(num),
            })
            .collect();
    }
}

#[cfg(test)]
mod tests;
