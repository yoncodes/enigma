use crate::GameDB;

impl GameDB {
    pub fn skill_target_type(&self, logic_target: &str) -> Option<i32> {
        let code = logic_target.split('#').next()?;
        self.skill_target_type_define
            .iter()
            .find(|row| row.logic_target == code)
            .map(|row| row.define)
    }

    pub fn battle_selection_skill_id(&self, selection_id: i32) -> Option<i32> {
        // Server-side battle_selection -> skill mapping not shipped in client excel2json.
        let skill_id = match selection_id {
            3303014 => 104331009,
            3303015 => 104331010,
            3303016 => 117371037,
            _ => return None,
        };
        self.skill.get(skill_id).map(|_| skill_id)
    }
}

#[cfg(test)]
mod tests;
