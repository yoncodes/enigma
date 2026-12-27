use super::*;
use crate::engine::skill::behavior::magic_circle;

impl BattleManagers {
    pub(crate) fn execute_entity(
        &mut self,
        command: entity::EntityCommand,
    ) -> Result<entity::EntityChanges, entity::EntityCommandError> {
        let catalog = self.catalog();
        let combat_capacity = self.combat_capacity(command.source_uid);
        let previous_current_hp = self.hp.current(command.target_uid);
        let mut changes = self.entity.execute_command_with_capacity(
            catalog,
            command,
            &self.hp,
            combat_capacity,
        )?;
        if matches!(
            changes.operation,
            entity::EntityOperation::SummonCombatant { .. }
                | entity::EntityOperation::SummonSpecial { .. }
                | entity::EntityOperation::Transform { .. }
        ) {
            changes.entity.ex_point_max = catalog.entity_ex_point_max(
                changes.entity.ex_point_max,
                changes.entity.model_id,
                changes.entity.level.unwrap_or(1),
            );
            self.entity.update(changes.entity.clone());
        }
        if matches!(changes.operation, entity::EntityOperation::Transform { .. }) {
            changes.entity.ex_point = Some(self.ex_point.get(changes.target_uid));
            changes.entity.shield_value = Some(self.hp.shield(changes.target_uid));
            self.eureka
                .sync_entity(changes.target_uid, &mut changes.entity);
            if !changes.operation.resets_state() {
                self.buff.sync_entity(&mut changes.entity);
            }
            self.entity.update(changes.entity.clone());
        }
        if !matches!(
            changes.operation,
            entity::EntityOperation::ChangeCareer { .. }
        ) {
            self.register_entity(&changes.entity);
        }
        if let entity::EntityOperation::Transform { parameters, .. } = changes.operation {
            if !changes.operation.resets_state() {
                let max_hp_delta = crate::engine::skill::buff_act::attr::preserved_max_hp_delta(
                    self,
                    changes.target_uid,
                );
                if max_hp_delta != 0 {
                    self.hp
                        .change_max_snapshot(changes.target_uid, max_hp_delta, 0);
                    let max_hp = self.hp.max(changes.target_uid);
                    let restored_hp = (i64::from(max_hp) * i64::from(parameters[0].max(0)) / 1_000)
                        .clamp(0, i64::from(i32::MAX)) as i32;
                    let current_hp = previous_current_hp
                        .saturating_add(restored_hp)
                        .clamp(0, max_hp);
                    self.hp.resync_current(changes.target_uid, current_hp);
                    self.hp.sync_entity(&mut changes.entity);
                }
            }
            self.project_primary_attributes(&mut changes.entity);
            self.entity.update(changes.entity.clone());
        }
        if let Some(replaced_uid) = changes.replaced_uid {
            self.buff.clear_replaced_owner(replaced_uid);
        }
        if matches!(
            changes.operation,
            entity::EntityOperation::SummonCombatant { .. }
        ) && let Some(team) = changes.entity.team_type
            && let Some((_, _, skills)) = magic_circle::opposing_round_start_skills(team, self)
        {
            for skill_id in skills {
                if !changes.entity.passive_skill.contains(&skill_id) {
                    changes.entity.passive_skill.push(skill_id);
                }
            }
        }
        Ok(changes)
    }

    pub(crate) fn execute_entity_skill(
        &mut self,
        command: entity::EntitySkillCommand,
    ) -> Result<(), entity::EntityCommandError> {
        self.entity.execute_skill_command(command)
    }

    pub(crate) fn execute_move_front(
        &mut self,
        command: entity::position::MoveFrontCommand,
    ) -> Result<Option<entity::position::MoveFrontChanges>, entity::position::MoveFrontError> {
        let changes = self.entity.execute_move_front(command)?;
        if changes
            .as_ref()
            .is_some_and(|changes| !changes.displaced.is_empty())
        {
            let order = self.entity.ordered_uids().collect::<Vec<_>>();
            self.buff.sync_entity_order(&order);
        }
        Ok(changes)
    }

    pub(crate) fn execute_move_back(
        &mut self,
        command: entity::position::MoveBackCommand,
    ) -> Result<Option<entity::position::MoveBackChanges>, entity::position::MoveBackError> {
        let changes = self.entity.execute_move_back(command, &self.hp)?;
        if changes.is_some() {
            let order = self.entity.ordered_uids().collect::<Vec<_>>();
            self.buff.sync_entity_order(&order);
        }
        Ok(changes)
    }

    pub(crate) fn first_open_combat_position(&self, source_uid: i64) -> Option<i32> {
        self.entity.first_open_combat_position(
            source_uid,
            &self.hp,
            self.combat_capacity(source_uid),
        )
    }

    pub(crate) fn combat_position_available(&self, source_uid: i64, position: i32) -> bool {
        self.entity.combat_position_available(
            source_uid,
            position,
            &self.hp,
            self.combat_capacity(source_uid),
        )
    }

    fn combat_capacity(&self, source_uid: i64) -> i32 {
        match self.entity.team_type(source_uid) {
            Some(2) => match self.wave.combat_capacity() {
                Some(capacity) => capacity,
                None => entity::MAX_COMBAT_POSITION,
            },
            Some(1) => entity::MAX_COMBAT_POSITION,
            _ => 0,
        }
    }

    pub fn select_upgrade(
        &mut self,
        fight: &mut Fight,
        owner_uid: i64,
        upgrade_id: i32,
        option_id: i32,
    ) -> Option<upgrade::UpgradeApplied> {
        let mut managers = self.clone();
        let applied = managers.apply_upgrade(owner_uid, upgrade_id, option_id)?;
        *self = managers;
        self.sync_entities(fight);
        Some(applied)
    }

    pub(super) fn apply_upgrade_identity(
        &mut self,
        owner_uid: i64,
        origin: crate::engine::skill::rule::CommandOrigin,
        selection: &upgrade::UpgradeSelection,
    ) -> Option<card::CardChanges> {
        let mut entity = self.entity.snapshot(owner_uid)?;
        let base_group1 = entity.skill_group1.clone();
        let base_group2 = entity.skill_group2.clone();
        let enhance = entity
            .enhance_info_box
            .get_or_insert_with(|| EnhanceInfoBox {
                uid: Some(owner_uid),
                ..Default::default()
            });
        enhance
            .can_upgrade_ids
            .retain(|id| *id != selection.upgrade_id);
        if !enhance.upgraded_options.contains(&selection.option_id) {
            enhance.upgraded_options.push(selection.option_id);
        }
        for (from, to) in &selection.replace_passive_skills {
            if let Some(index) = entity.passive_skill.iter().position(|id| id == from) {
                entity.passive_skill[index] = *to;
            } else if !entity.passive_skill.contains(to) {
                entity.passive_skill.push(*to);
            }
        }
        for skill_id in &selection.add_passive_skill_ids {
            if !entity.passive_skill.contains(skill_id) {
                entity.passive_skill.push(*skill_id);
            }
        }
        if selection.replace_big_skill > 0 {
            entity.ex_skill = Some(selection.replace_big_skill);
        }
        if !selection.replace_skill_group1.is_empty() {
            entity.skill_group1 = selection.replace_skill_group1.clone();
        }
        if !selection.replace_skill_group2.is_empty() {
            entity.skill_group2 = selection.replace_skill_group2.clone();
        }
        self.entity.update(entity);

        self.execute_card(card::CardCommand::ReplaceUpgradeSkills(
            card::CardReplaceOwnerSkills {
                origin,
                owner_uid,
                base_group1,
                base_group2,
                replacement_group1: selection.replace_skill_group1.clone(),
                replacement_group2: selection.replace_skill_group2.clone(),
            },
        ))
        .ok()
    }

    pub fn register_entity(&mut self, entity: &FightEntityInfo) {
        let catalog = self.catalog();
        self.entity.register(catalog, entity);
        self.register_entity_state(entity);
    }

    fn register_entity_state(&mut self, entity: &FightEntityInfo) {
        let catalog = self.catalog();
        let team_type = entity.team_type.unwrap_or_default();
        self.attribute.register_with_catalog(catalog, entity);
        self.hp.register(entity);
        self.toughness.register_configured(catalog, entity);
        self.ex_point.register_configured(catalog, entity);
        self.eureka.register(entity);
        self.card.register_skill_groups(entity);
        self.buff.register_entity(entity, team_type);
        let entity_order = self.entity.ordered_uids().collect::<Vec<_>>();
        self.buff.sync_entity_order(&entity_order);
    }

    pub(crate) fn promote_reserves(
        &mut self,
        fight: &mut Fight,
    ) -> crate::engine::fight::reserve::PromotionBatch {
        let promotions = crate::engine::mechanic::reserve_cycle::promote(
            self,
            crate::engine::mechanic::reserve_cycle::Window::EndOfPhase,
        );
        self.sync_entities(fight);
        promotions
    }

    pub(crate) fn promote_immediate_reserves(
        &mut self,
    ) -> crate::engine::fight::reserve::PromotionBatch {
        crate::engine::mechanic::reserve_cycle::promote(
            self,
            crate::engine::mechanic::reserve_cycle::Window::ActionDrain,
        )
    }

    pub(crate) fn queue_reserve_cycle(
        &mut self,
        command: crate::engine::fight::reserve::CycleCommand,
    ) -> crate::engine::fight::reserve::ReserveQueued {
        let catalog = self.catalog();
        let queued = self.entity.queue_reserve_cycle(catalog, command);
        self.register_entity_state(&queued.entity);
        queued
    }

    pub(crate) fn advance_wave(
        &mut self,
        fight: &mut Fight,
        round: i32,
    ) -> anyhow::Result<Option<wave::WaveAdvanced>> {
        self.sync_entities(fight);
        let catalog = self.catalog();
        let Some(roster) = self.wave.advance(catalog)? else {
            return Ok(None);
        };
        self.entity
            .replace_team_roster(catalog, 2, &roster.entitys, &roster.sub_entitys);
        for entity in roster.entitys.iter().chain(&roster.sub_entitys) {
            self.register_entity_state(entity);
        }
        fight.cur_wave = Some(roster.wave);
        fight.cur_round = Some(round);
        fight.is_record = Some(false);
        self.sync_entities(fight);
        self.sync_roster(fight);
        Ok(Some(wave::WaveAdvanced {
            wave: roster.wave,
            entering_uids: roster.entering_uids,
            fight: fight.clone(),
        }))
    }
}
