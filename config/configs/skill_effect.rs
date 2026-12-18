// Auto-generated from JSON data
// Do not edit manually

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillEffect {
    pub behavior1: String,
    pub behavior10: String,
    pub behavior11: String,
    pub behavior12: String,
    pub behavior13: String,
    pub behavior14: String,
    pub behavior15: String,
    pub behavior16: String,
    pub behavior17: String,
    pub behavior18: String,
    pub behavior19: String,
    pub behavior2: String,
    pub behavior20: String,
    pub behavior3: String,
    pub behavior4: String,
    pub behavior5: String,
    pub behavior6: String,
    pub behavior7: String,
    pub behavior8: String,
    pub behavior9: String,
    #[serde(rename = "behaviorTarget1")]
    pub behavior_target1: String,
    #[serde(rename = "behaviorTarget10")]
    pub behavior_target10: String,
    #[serde(rename = "behaviorTarget11")]
    pub behavior_target11: String,
    #[serde(rename = "behaviorTarget12")]
    pub behavior_target12: String,
    #[serde(rename = "behaviorTarget13")]
    pub behavior_target13: String,
    #[serde(rename = "behaviorTarget14")]
    pub behavior_target14: String,
    #[serde(rename = "behaviorTarget15")]
    pub behavior_target15: String,
    #[serde(rename = "behaviorTarget16")]
    pub behavior_target16: String,
    #[serde(rename = "behaviorTarget17")]
    pub behavior_target17: String,
    #[serde(rename = "behaviorTarget18")]
    pub behavior_target18: String,
    #[serde(rename = "behaviorTarget19")]
    pub behavior_target19: String,
    #[serde(rename = "behaviorTarget2")]
    pub behavior_target2: String,
    #[serde(rename = "behaviorTarget20")]
    pub behavior_target20: String,
    #[serde(rename = "behaviorTarget3")]
    pub behavior_target3: String,
    #[serde(rename = "behaviorTarget4")]
    pub behavior_target4: String,
    #[serde(rename = "behaviorTarget5")]
    pub behavior_target5: String,
    #[serde(rename = "behaviorTarget6")]
    pub behavior_target6: String,
    #[serde(rename = "behaviorTarget7")]
    pub behavior_target7: String,
    #[serde(rename = "behaviorTarget8")]
    pub behavior_target8: String,
    #[serde(rename = "behaviorTarget9")]
    pub behavior_target9: String,
    #[serde(rename = "bigSkillPoint")]
    pub big_skill_point: i32,
    #[serde(rename = "clientIgnoreCondition")]
    pub client_ignore_condition: String,
    pub condition1: String,
    pub condition10: String,
    pub condition11: String,
    pub condition12: String,
    pub condition13: String,
    pub condition14: String,
    pub condition15: String,
    pub condition16: String,
    pub condition17: String,
    pub condition18: String,
    pub condition19: String,
    pub condition2: String,
    pub condition20: String,
    pub condition3: String,
    pub condition4: String,
    pub condition5: String,
    pub condition6: String,
    pub condition7: String,
    pub condition8: String,
    pub condition9: String,
    #[serde(rename = "conditionTarget1")]
    pub condition_target1: String,
    #[serde(rename = "conditionTarget10")]
    pub condition_target10: String,
    #[serde(rename = "conditionTarget11")]
    pub condition_target11: String,
    #[serde(rename = "conditionTarget12")]
    pub condition_target12: String,
    #[serde(rename = "conditionTarget13")]
    pub condition_target13: String,
    #[serde(rename = "conditionTarget14")]
    pub condition_target14: String,
    #[serde(rename = "conditionTarget15")]
    pub condition_target15: String,
    #[serde(rename = "conditionTarget16")]
    pub condition_target16: String,
    #[serde(rename = "conditionTarget17")]
    pub condition_target17: String,
    #[serde(rename = "conditionTarget18")]
    pub condition_target18: String,
    #[serde(rename = "conditionTarget19")]
    pub condition_target19: String,
    #[serde(rename = "conditionTarget2")]
    pub condition_target2: String,
    #[serde(rename = "conditionTarget20")]
    pub condition_target20: String,
    #[serde(rename = "conditionTarget3")]
    pub condition_target3: String,
    #[serde(rename = "conditionTarget4")]
    pub condition_target4: String,
    #[serde(rename = "conditionTarget5")]
    pub condition_target5: String,
    #[serde(rename = "conditionTarget6")]
    pub condition_target6: String,
    #[serde(rename = "conditionTarget7")]
    pub condition_target7: String,
    #[serde(rename = "conditionTarget8")]
    pub condition_target8: String,
    #[serde(rename = "conditionTarget9")]
    pub condition_target9: String,
    #[serde(rename = "damageRate")]
    pub damage_rate: i32,
    pub desc: String,
    #[serde(rename = "effectTag")]
    pub effect_tag: i32,
    pub id: i32,
    #[serde(rename = "isBigSkill")]
    pub is_big_skill: i32,
    #[serde(rename = "isExtra")]
    pub is_extra: i32,
    #[serde(rename = "isQteBlock")]
    pub is_qte_block: i32,
    pub limit1: i32,
    pub limit10: i32,
    pub limit11: i32,
    pub limit12: i32,
    pub limit13: i32,
    pub limit14: i32,
    pub limit15: i32,
    pub limit16: i32,
    pub limit17: i32,
    pub limit18: i32,
    pub limit19: i32,
    pub limit2: i32,
    pub limit20: i32,
    pub limit3: i32,
    pub limit4: i32,
    pub limit5: i32,
    pub limit6: i32,
    pub limit7: i32,
    pub limit8: i32,
    pub limit9: i32,
    #[serde(rename = "logicTarget")]
    pub logic_target: String,
    #[serde(rename = "needExPoint")]
    pub need_ex_point: i32,
    #[serde(rename = "powerCost")]
    pub power_cost: String,
    #[serde(rename = "qtePowerCost")]
    pub qte_power_cost: String,
    #[serde(rename = "resistancesTag")]
    pub resistances_tag: String,
    #[serde(rename = "roundLimit1")]
    pub round_limit1: i32,
    #[serde(rename = "roundLimit10")]
    pub round_limit10: i32,
    #[serde(rename = "roundLimit11")]
    pub round_limit11: i32,
    #[serde(rename = "roundLimit12")]
    pub round_limit12: i32,
    #[serde(rename = "roundLimit13")]
    pub round_limit13: i32,
    #[serde(rename = "roundLimit14")]
    pub round_limit14: i32,
    #[serde(rename = "roundLimit15")]
    pub round_limit15: i32,
    #[serde(rename = "roundLimit16")]
    pub round_limit16: i32,
    #[serde(rename = "roundLimit17")]
    pub round_limit17: i32,
    #[serde(rename = "roundLimit18")]
    pub round_limit18: i32,
    #[serde(rename = "roundLimit19")]
    pub round_limit19: i32,
    #[serde(rename = "roundLimit2")]
    pub round_limit2: i32,
    #[serde(rename = "roundLimit20")]
    pub round_limit20: i32,
    #[serde(rename = "roundLimit3")]
    pub round_limit3: i32,
    #[serde(rename = "roundLimit4")]
    pub round_limit4: i32,
    #[serde(rename = "roundLimit5")]
    pub round_limit5: i32,
    #[serde(rename = "roundLimit6")]
    pub round_limit6: i32,
    #[serde(rename = "roundLimit7")]
    pub round_limit7: i32,
    #[serde(rename = "roundLimit8")]
    pub round_limit8: i32,
    #[serde(rename = "roundLimit9")]
    pub round_limit9: i32,
    #[serde(rename = "showTag")]
    pub show_tag: i32,
    #[serde(rename = "skillEffectType")]
    pub skill_effect_type: i32,
    #[serde(rename = "targetLimit")]
    pub target_limit: i32,
    #[serde(rename = "type")]
    pub r#type: i32,
}
use std::collections::HashMap;

pub struct SkillEffectTable {
    records: Vec<SkillEffect>,
    by_id: HashMap<i32, usize>,
}

impl SkillEffectTable {
    pub fn load(path: &str) -> anyhow::Result<Self> {
        let records: Vec<SkillEffect> = crate::load_rows(path)?;

        let mut by_id = HashMap::with_capacity(records.len());

        for (idx, record) in records.iter().enumerate() {
            by_id.insert(record.id, idx);
        }

        Ok(Self {
            records,
            by_id,
        })
    }

    #[inline]
    pub fn get(&self, id: i32) -> Option<&SkillEffect> {
        self.by_id.get(&id).map(|&i| &self.records[i])
    }

    #[inline]
    pub fn all(&self) -> &[SkillEffect] {
        &self.records
    }

    #[inline]
    pub fn iter(&self) -> std::slice::Iter<'_, SkillEffect> {
        self.records.iter()
    }

    pub fn len(&self) -> usize { self.records.len() }
    pub fn is_empty(&self) -> bool { self.records.is_empty() }
}