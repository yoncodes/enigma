use sonettobuf::{Fight, PlayerSkillInfo};

#[derive(Debug, Clone, Copy)]
struct ClothSkill {
    skill_id: Option<i32>,
    cooldown: Option<i32>,
    cost: Option<i32>,
    uses: usize,
}

/// Cooldown, cost and use count of the attacker's tuning skills.
#[derive(Debug, Clone, Default)]
pub struct ClothSkillManager {
    skills: Vec<ClothSkill>,
}

impl ClothSkillManager {
    pub(crate) fn seed(fight: &Fight) -> Self {
        let skills = fight
            .attacker
            .iter()
            .flat_map(|team| &team.skill_infos)
            .map(|info| ClothSkill {
                skill_id: info.skill_id,
                cooldown: info.cd,
                cost: info.need_power,
                uses: 0,
            })
            .collect();
        Self { skills }
    }

    fn skill(&self, skill_id: i32) -> Option<&ClothSkill> {
        self.skills
            .iter()
            .find(|skill| skill.skill_id == Some(skill_id))
    }

    /// Prior uses of a ready skill; `None` when the skill is unknown or cooling down.
    pub(crate) fn ready_uses(&self, skill_id: i32) -> Option<usize> {
        self.skill(skill_id)
            .filter(|skill| skill.cooldown.unwrap_or_default() <= 0)
            .map(|skill| skill.uses)
    }

    #[cfg(test)]
    pub(crate) fn uses(&self, skill_id: i32) -> usize {
        self.skill(skill_id).map_or(0, |skill| skill.uses)
    }

    pub(crate) fn record_use(&mut self, skill_id: i32, next_cost: i32, cooldown: i32) {
        if let Some(skill) = self
            .skills
            .iter_mut()
            .find(|skill| skill.skill_id == Some(skill_id))
        {
            skill.uses += 1;
            skill.cost = Some(next_cost);
            skill.cooldown = Some(cooldown);
        }
    }

    pub(crate) fn begin_round(&mut self) {
        for skill in &mut self.skills {
            skill.cooldown = Some(skill.cooldown.unwrap_or_default().saturating_sub(1).max(0));
        }
    }

    pub(crate) fn project(&self, infos: &mut [PlayerSkillInfo]) {
        for (info, skill) in infos.iter_mut().zip(&self.skills) {
            info.cd = skill.cooldown;
            info.need_power = skill.cost;
        }
    }
}
