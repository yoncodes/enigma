use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct QteSkillGroupRow {
    pub active_id: i32,
    pub end_id: i32,
    pub passive_id1: i32,
    pub passive_id2: i32,
}

pub fn configured_card_choices(
    game_data: &config::GameDB,
    skill_id: i32,
) -> impl Iterator<Item = i32> + '_ {
    game_data
        .fight_card_choice
        .get(skill_id)
        .into_iter()
        .flat_map(|row| row.choice_sk_ills.split('#'))
        .filter_map(|skill_id| skill_id.trim().parse().ok())
}

pub(crate) fn card_enchant_current_hp_loss_permille(
    game_data: &config::GameDB,
    enchant_id: i32,
) -> Option<i32> {
    let feature = &game_data.card_enchant.get(enchant_id)?.feature;
    let parts = feature.split('#').collect::<Vec<_>>();
    let [kind, attacker_rate, defender_rate] = parts.as_slice() else {
        return None;
    };
    if *kind != "burn" {
        return None;
    }
    let attacker_rate = attacker_rate.parse::<i32>().ok()?;
    let defender_rate = defender_rate.parse::<i32>().ok()?;
    (attacker_rate > 0 && attacker_rate == defender_rate).then_some(attacker_rate)
}

impl BattleCatalog {
    pub(crate) fn skill_effect_id(self, skill_id: i32) -> i32 {
        self.game_data
            .skill
            .get(skill_id)
            .map(|skill| skill.skill_effect)
            .filter(|effect_id| *effect_id != 0)
            .unwrap_or(skill_id)
    }

    pub(crate) fn skill_hero_id(self, skill_id: i32) -> Option<i32> {
        self.game_data
            .skill
            .get(skill_id)
            .map(|skill| skill.hero_id)
    }

    pub(crate) fn skill_big_skill_point(self, skill_id: i32) -> i32 {
        self.skill_effect(skill_id)
            .map(|effect| effect.big_skill_point)
            .unwrap_or_default()
    }

    pub(crate) fn skill_moxie_exempt(self, skill_id: i32) -> bool {
        self.skill_effect(skill_id)
            .is_some_and(|effect| effect.need_ex_point == 1)
    }

    pub(crate) fn skill_is_big(self, skill_id: i32) -> bool {
        self.skill_effect(skill_id)
            .is_some_and(|effect| effect.is_big_skill != 0)
    }

    pub(crate) fn skill_next_id(self, skill_id: i32) -> Option<i32> {
        self.game_data
            .skill_next
            .get(skill_id)
            .map(|row| row.next_id)
            .filter(|next_id| *next_id > 0)
    }

    pub(crate) fn is_qte_skill(self, skill_id: i32) -> bool {
        self.skill_effect(skill_id)
            .is_some_and(|effect| effect.r#type == 3)
    }

    pub(crate) fn is_qte_block(self, skill_id: i32) -> bool {
        self.skill_effect(skill_id)
            .is_some_and(|effect| effect.is_qte_block != 0)
    }

    pub(crate) fn qte_skill_group(self, group_id: i32) -> Option<QteSkillGroupRow> {
        let row = self
            .game_data
            .fight_qte_skillgroup
            .iter()
            .find(|row| row.qte_goup_id == group_id)?;
        Some(QteSkillGroupRow {
            active_id: row.active_id,
            end_id: row.end_id,
            passive_id1: row.passive_id1,
            passive_id2: row.passive_id2,
        })
    }

    pub(crate) fn qte_power_cost(self, skill_id: i32) -> Option<(i32, i32)> {
        let raw = self.skill_effect(skill_id)?.qte_power_cost.trim();
        if raw.is_empty() {
            return None;
        }
        let (energy_type, count) = raw.split_once('#')?;
        let energy_type = energy_type.trim().parse::<i32>().ok()?;
        let count = count.trim().parse::<i32>().ok()?;
        (energy_type > 0 && count > 0).then_some((energy_type, count))
    }

    pub(crate) fn skill_effect_tag(self, skill_id: i32) -> i32 {
        self.skill_effect(skill_id)
            .map(|effect| effect.effect_tag)
            .unwrap_or_default()
    }

    pub(crate) fn skill_target_limit(self, skill_id: i32) -> i32 {
        self.skill_effect(skill_id)
            .map(|effect| effect.target_limit)
            .unwrap_or_default()
    }

    pub(crate) fn skill_target_type(self, skill_id: i32) -> Option<i32> {
        self.game_data
            .skill_target_type(&self.skill_effect(skill_id)?.logic_target)
    }

    pub(crate) fn skill_extra_kind(self, skill_id: i32) -> Option<i32> {
        self.skill_effect(skill_id).map(|effect| effect.is_extra)
    }

    #[cfg(test)]
    pub(crate) fn skill_type(self, skill_id: i32) -> i32 {
        self.skill_effect(skill_id)
            .map(|effect| effect.r#type)
            .unwrap_or_default()
    }

    pub(crate) fn skill_is_attack(self, skill_id: i32) -> bool {
        self.skill_effect(skill_id).is_some_and(|effect| {
            effect.damage_rate > 0
                || matches!(
                    effect.effect_tag,
                    tag if tag
                        == crate::engine::skill::effect::catalog::SkillEffectTag::RealityDamage
                            as i32
                        || tag
                            == crate::engine::skill::effect::catalog::SkillEffectTag::MentalDamage
                                as i32
                )
        })
    }

    pub(crate) fn player_skills(self, cloth_id: Option<i32>) -> Vec<ConfiguredPlayerSkill> {
        let Some(cloth) = self.cloth(cloth_id) else {
            return Vec::new();
        };

        [
            ConfiguredPlayerSkill {
                skill_id: cloth.skill1,
                need_power: Some(cloth.use_power1.first().copied().unwrap_or(0)),
            },
            ConfiguredPlayerSkill {
                skill_id: cloth.skill2,
                need_power: Some(cloth.use_power2.first().copied().unwrap_or(0)),
            },
            ConfiguredPlayerSkill {
                skill_id: cloth.skill3,
                need_power: None,
            },
        ]
        .into_iter()
        .filter(|skill| skill.skill_id != 0)
        .collect()
    }

    pub(crate) fn cloth_power(self, fight: &sonettobuf::Fight) -> Option<ClothPower> {
        let cloth = self.cloth(fight.attacker.as_ref()?.cloth_id)?;
        Some(ClothPower::configured(
            cloth.max_power,
            cloth.r#use,
            cloth.use_device_card,
            cloth.r#move,
            cloth.compose,
            &cloth.recover,
        ))
    }

    pub(crate) fn cloth_skill_terms(
        self,
        cloth_id: Option<i32>,
        skill_id: i32,
        use_count: usize,
    ) -> Option<(i32, i32, i32)> {
        let cloth = self.cloth(cloth_id)?;
        let (costs, cooldown) = if cloth.skill1 == skill_id {
            (&cloth.use_power1, cloth.cd1)
        } else if cloth.skill2 == skill_id {
            (&cloth.use_power2, cloth.cd2)
        } else {
            return None;
        };
        let cost = *costs.get(use_count.min(costs.len().checked_sub(1)?))?;
        let next_cost = *costs
            .get((use_count + 1).min(costs.len().saturating_sub(1)))
            .unwrap_or(&cost);
        Some((cost, next_cost, cooldown))
    }

    pub(crate) fn is_device_discard_cloth_skill(
        self,
        cloth_id: Option<i32>,
        skill_id: i32,
    ) -> bool {
        let Some(cloth) = self.cloth(cloth_id) else {
            return false;
        };
        cloth.use_device_card > 0
            && cloth.skill1 == skill_id
            && self.skill_effect(skill_id).is_some_and(|effect| {
                !crate::engine::skill::effect::catalog::has_configured_behaviors(effect)
            })
    }

    pub(crate) fn card_enchant_excluded_ids(self, enchant_id: i32) -> Vec<i32> {
        self.card_enchant_ids(enchant_id, |row| &row.exclude_types)
    }

    pub(crate) fn card_enchant_rejected_ids(self, enchant_id: i32) -> Vec<i32> {
        self.card_enchant_ids(enchant_id, |row| &row.reject_types)
    }

    pub(crate) fn card_enchant_current_hp_loss_permille(self, enchant_id: i32) -> Option<i32> {
        card_enchant_current_hp_loss_permille(self.game_data, enchant_id)
    }

    pub(crate) fn card_enchant_dec_stage(self, enchant_id: i32) -> Option<i32> {
        self.game_data
            .card_enchant
            .get(enchant_id)
            .map(|row| row.dec_stage)
    }

    pub(crate) fn skill_rank(self, skill_id: i32) -> i32 {
        self.game_data
            .skill
            .get(skill_id)
            .map(|row| row.skill_rank)
            .unwrap_or_default()
    }

    pub(crate) fn card_skill_rank(self, card: &sonettobuf::CardInfo) -> i32 {
        card.skill_id
            .and_then(|skill_id| self.game_data.skill.get(skill_id))
            .map(|row| row.skill_rank)
            .unwrap_or_else(|| card.card_effect.unwrap_or_default())
    }

    pub(crate) fn card_choice_skills(self, skill_id: i32) -> Vec<i32> {
        configured_card_choices(self.game_data, skill_id).collect()
    }

    pub(crate) fn skill_is_ultimate_for_model(self, skill_id: i32, model_id: i32) -> bool {
        self.game_data
            .skill
            .get(skill_id)
            .is_some_and(|skill| skill.hero_id == model_id && self.skill_is_big(skill_id))
    }

    pub(crate) fn trial_skill_groups(
        self,
        trial_id: i32,
        model_id: i32,
    ) -> Option<ConfiguredSkillGroups> {
        let trial_id = (trial_id > 0).then_some(trial_id)?;
        let trial = self.game_data.hero_trial.get(trial_id)?;
        if model_id <= 0 || trial.hero_id != model_id {
            return None;
        }
        if configured_conduit_device_id_for_rank(
            self.game_data,
            trial.hero_id,
            trial.ex_skill_lv,
            trial.facets_id,
            trial.facetslevel,
        )
        .is_some()
        {
            return Some(ConfiguredSkillGroups {
                group1: Vec::new(),
                group2: Vec::new(),
            });
        }
        let (group1, group2, _) = crate::engine::entity::skill::Skill::trial(
            self.game_data,
            trial,
            crate::engine::entity::stats::configured_rank(self.game_data, model_id, trial.level),
        );
        Some(ConfiguredSkillGroups { group1, group2 })
    }

    pub(crate) fn skill_effects_for_fight(
        self,
        fight: &sonettobuf::Fight,
    ) -> crate::engine::skill::effect::SkillEffectCatalog {
        let mut catalog =
            crate::engine::skill::effect::SkillEffectCatalog::from_fight(self.game_data, fight);
        let configured_trial_roots = crate::engine::manager::entities(fight)
            .filter_map(|entity| {
                self.trial_skill_groups(
                    entity.trial_id.unwrap_or_default(),
                    entity.model_id.unwrap_or_default(),
                )
                .map(|configured| (entity, configured))
            })
            .flat_map(|(entity, configured)| {
                let group1 = if entity.skill_group1.is_empty() {
                    configured.group1
                } else {
                    Vec::new()
                };
                let group2 = if entity.skill_group2.is_empty() {
                    configured.group2
                } else {
                    Vec::new()
                };
                group1.into_iter().chain(group2)
            })
            .collect::<Vec<_>>();
        catalog.extend_roots_and_warn(self.game_data, configured_trial_roots, []);
        catalog
    }

    pub(crate) fn extend_skill_roots(
        self,
        catalog: &mut crate::engine::skill::effect::SkillEffectCatalog,
        skill_ids: impl IntoIterator<Item = i32>,
        buff_ids: impl IntoIterator<Item = i32>,
    ) {
        catalog.extend_roots_and_warn(self.game_data, skill_ids, buff_ids);
    }

    pub(crate) fn extend_skill_entities<'a>(
        self,
        catalog: &mut crate::engine::skill::effect::SkillEffectCatalog,
        entities: impl IntoIterator<Item = &'a sonettobuf::FightEntityInfo>,
    ) {
        catalog.extend_entities_and_warn(self.game_data, entities);
    }

    fn skill_effect(self, skill_id: i32) -> Option<&'static config::skill_effect::SkillEffect> {
        self.game_data
            .skill_effect
            .get(self.skill_effect_id(skill_id))
    }

    fn card_enchant_ids(
        self,
        enchant_id: i32,
        field: impl FnOnce(&config::card_enchant::CardEnchant) -> &str,
    ) -> Vec<i32> {
        self.game_data
            .card_enchant
            .get(enchant_id)
            .map(field)
            .into_iter()
            .flat_map(|raw| raw.split('#'))
            .filter_map(|id| id.parse().ok())
            .collect()
    }

    fn cloth(self, cloth_id: Option<i32>) -> Option<&'static config::cloth_level::ClothLevel> {
        cloth(self.game_data, cloth_id)
    }
}

pub(crate) fn tuning_passive(game_data: &config::GameDB, fight: &sonettobuf::Fight) -> Option<i32> {
    let cloth = cloth(game_data, fight.attacker.as_ref()?.cloth_id)?;
    let raw = cloth.passive_skills.trim();
    if raw.is_empty() {
        return None;
    }
    if let Some((tuning_id, skill_id)) = raw.split_once('#')
        && tuning_id.trim().parse().ok() == Some(cloth.id)
        && let Ok(skill_id) = skill_id.trim().parse::<i32>()
        && game_data.skill.get(skill_id).is_some()
    {
        return Some(skill_id);
    }
    tracing::warn!(
        cloth_id = cloth.id,
        level = cloth.level,
        raw,
        "unsupported tuning passive"
    );
    None
}

fn cloth(
    game_data: &config::GameDB,
    cloth_id: Option<i32>,
) -> Option<&config::cloth_level::ClothLevel> {
    let cloth_id = cloth_id.unwrap_or(1);
    game_data
        .cloth_level
        .iter()
        .find(|cloth| cloth.id == cloth_id && cloth.level == 1)
}
