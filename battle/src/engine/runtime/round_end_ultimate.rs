use crate::engine::skill::target::TargetPool;

use super::BattleRuntime;

impl BattleRuntime {
    pub fn round_end_ultimate_checks(&self, owner_uid: i64) -> Vec<(i32, i32)> {
        let Some(catalog) = self.catalog_data else {
            return Vec::new();
        };
        let pool =
            TargetPool::from_fight_with_catalog(catalog, &self.fight).runtime_view(&self.managers);
        let Some(owner) = pool.entity(owner_uid) else {
            return Vec::new();
        };
        crate::engine::skill::subscriber::active_skills(&pool, &self.managers)
            .into_iter()
            .filter_map(|(source_uid, skill_id)| {
                if source_uid != owner_uid {
                    return None;
                }
                let (tag, opcode) = self.catalog.round_end_ultimate_check(skill_id)?;
                owner.has_ultimate_tag(tag).then_some((skill_id, opcode))
            })
            .collect()
    }
}
