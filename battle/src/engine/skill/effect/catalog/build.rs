use super::parse::{
    RawSlot, SlotParseError, monster_model_skills, numeric_ids, parse_slot_with_passive,
    parse_target, row_slots, rule_issue, target_issue,
};
use super::*;
use crate::engine::skill::behavior::registry::BehaviorConfigError;

fn qte_group_skills(db: &GameDB, qte_skill_group: Option<i32>) -> [i32; 4] {
    let Some(group) = qte_skill_group.and_then(|id| {
        db.fight_qte_skillgroup
            .iter()
            .find(|row| row.qte_goup_id == id)
    }) else {
        return [0; 4];
    };
    [
        group.active_id,
        group.end_id,
        group.passive_id1,
        group.passive_id2,
    ]
}

impl SkillEffectCatalog {
    pub fn from_game_db(db: &GameDB) -> Self {
        let mut catalog = Self::default();
        catalog.index_assassination_stack_grants(db);

        for row in db.skill_effect.all() {
            catalog.insert_configured_effect(db, row);
        }

        for skill in db.skill.all() {
            if skill.skill_effect != 0 {
                catalog.insert_alias(skill.id, skill.skill_effect);
            }
        }

        catalog
    }

    /// Compiles only the skill and effect closure reachable from one fight roster.
    pub fn from_fight(db: &GameDB, fight: &Fight) -> Self {
        let mut skills = Vec::new();
        let mut buffs = Vec::new();
        for team in [fight.attacker.as_ref(), fight.defender.as_ref()]
            .into_iter()
            .flatten()
        {
            for entity in team
                .entitys
                .iter()
                .chain(&team.sub_entitys)
                .chain(&team.sp_entitys)
                .chain(&team.sp_fight_entities)
                .chain(team.assist_boss.iter())
                .chain(team.emitter.iter())
                .chain(team.player_entity.iter())
                .chain(team.vorpalith.iter())
            {
                skills.extend(entity.skill_group1.iter().copied());
                skills.extend(entity.skill_group2.iter().copied());
                skills.extend(entity.passive_skill.iter().copied());
                skills.extend(entity.ex_skill);
                skills.extend(
                    qte_group_skills(db, entity.qte_skill_group)
                        .into_iter()
                        .filter(|&skill_id| skill_id > 0),
                );
                buffs.extend(
                    entity
                        .buffs
                        .iter()
                        .chain(&entity.no_effect_buffs)
                        .filter_map(|buff| buff.buff_id),
                );
            }
            skills.extend(team.skill_infos.iter().filter_map(|skill| skill.skill_id));
            skills.extend(
                team.assist_boss_info
                    .iter()
                    .flat_map(|info| &info.skills)
                    .filter_map(|skill| skill.skill_id),
            );
            if let Some(boss_id) = team.assist_boss.as_ref().and_then(|boss| boss.model_id) {
                for row in db
                    .tower_assist_boss_change
                    .iter()
                    .filter(|row| row.boss_id == boss_id)
                {
                    if let Some(active) =
                        crate::engine::mechanic::assist_boss_change::parse_active_skills(
                            &row.active_skills,
                        )
                    {
                        skills.extend(active.into_iter().filter_map(|skill| skill.skill_id));
                    }
                    skills.extend(numeric_ids(&row.passive_skills));
                    skills.extend(numeric_ids(&row.replace_passive_skills));
                }
            }
        }
        if let Some(battle) = crate::engine::fight::configured_battle(db, fight) {
            for rule_id in
                numeric_ids(&battle.addition_rule).chain(numeric_ids(&battle.hidden_rule))
            {
                if let Some(rule) = db.rule.get(rule_id) {
                    skills
                        .extend(numeric_ids(&rule.effect).filter(|id| db.skill.get(*id).is_some()));
                }
            }
        }
        skills.extend(
            crate::catalog::act229_custom_rules(db, &fight.custom_data)
                .into_iter()
                .map(|rule| rule.skill_id),
        );
        skills.extend(crate::catalog::tuning_passive(db, fight));
        skills.extend(
            crate::catalog::rouge2_entry_rule_skills(db, fight)
                .into_iter()
                .map(|skill| skill.skill_id),
        );
        skills.extend(
            crate::engine::manager::conduit::ConduitManager::seed_with_game_data(db, fight)
                .skill_ids(),
        );
        let catalog = Self::from_roots(db, skills, buffs);
        catalog.warn_unsupported(db);
        catalog
    }

    pub fn extend_entities_and_warn<'a>(
        &mut self,
        db: &GameDB,
        entities: impl IntoIterator<Item = &'a sonettobuf::FightEntityInfo>,
    ) {
        let mut skills = Vec::new();
        let mut buffs = Vec::new();
        for entity in entities {
            skills.extend(entity.skill_group1.iter().copied());
            skills.extend(entity.skill_group2.iter().copied());
            skills.extend(entity.passive_skill.iter().copied());
            skills.extend(entity.ex_skill);
            skills.extend(
                qte_group_skills(db, entity.qte_skill_group)
                    .into_iter()
                    .filter(|&skill_id| skill_id > 0),
            );
            buffs.extend(
                entity
                    .buffs
                    .iter()
                    .chain(&entity.no_effect_buffs)
                    .filter_map(|buff| buff.buff_id),
            );
        }
        self.extend_roots(db, skills, buffs);
        self.warn_unsupported(db);
    }

    pub fn from_roots(
        db: &GameDB,
        skills: impl IntoIterator<Item = i32>,
        buffs: impl IntoIterator<Item = i32>,
    ) -> Self {
        let mut catalog = Self::default();
        catalog.extend_roots(db, skills, buffs);
        catalog
    }

    /// Extends the catalog from explicit skill and buff roots through config links.
    pub fn extend_roots(
        &mut self,
        db: &GameDB,
        skills: impl IntoIterator<Item = i32>,
        buffs: impl IntoIterator<Item = i32>,
    ) {
        if self.assassination_stack_grants.is_empty() {
            self.index_assassination_stack_grants(db);
        }
        let mut skills = skills
            .into_iter()
            .filter(|id| *id > 0)
            .collect::<VecDeque<_>>();
        let mut buffs = buffs
            .into_iter()
            .filter(|id| *id > 0)
            .collect::<VecDeque<_>>();
        let mut models = VecDeque::new();
        let mut summons = VecDeque::new();
        let mut seen_skills = HashSet::new();
        let mut seen_buffs = HashSet::new();
        let mut seen_models = HashSet::new();
        let mut seen_summons = HashSet::new();

        while !skills.is_empty() || !buffs.is_empty() || !models.is_empty() || !summons.is_empty() {
            while let Some(skill_id) = skills.pop_front() {
                if !seen_skills.insert(skill_id) {
                    continue;
                }
                skills.extend(crate::catalog::configured_card_choices(db, skill_id));
                let effect_id = db
                    .skill
                    .get(skill_id)
                    .map(|skill| skill.skill_effect)
                    .filter(|id| *id != 0)
                    .unwrap_or(skill_id);
                if effect_id != skill_id {
                    self.insert_alias(skill_id, effect_id);
                }
                let Some(row) = db.skill_effect.get(effect_id) else {
                    continue;
                };
                if self.effects.contains_key(&effect_id) {
                    continue;
                }
                let references = self.insert_configured_effect(db, row);
                skills.extend(references.skills);
                buffs.extend(references.buffs);
                models.extend(references.models);
                summons.extend(references.summons);
            }
            while let Some(buff_id) = buffs.pop_front() {
                if !seen_buffs.insert(buff_id) {
                    continue;
                }
                self.reachable_buffs.insert(buff_id);
                let Some(buff) = db.skill_buff.get(buff_id) else {
                    continue;
                };
                for raw in buff.features.split('|') {
                    let Some(feature) =
                        crate::engine::skill::buff_act::registry::resolve_feature(Some(db), raw)
                    else {
                        continue;
                    };
                    let Some(feature_id) = feature.act_id else {
                        continue;
                    };
                    if feature.is_malformed() {
                        continue;
                    }
                    if feature.definition.is_none() {
                        if db.skill_buff.get(feature_id).is_some() {
                            buffs.push_back(feature_id);
                        }
                        continue;
                    }
                    if !feature.arguments_supported {
                        continue;
                    }
                    let references = feature.references(Some(db));
                    skills.extend(references.skills);
                    buffs.extend(references.buffs);
                    models.extend(references.models);
                    summons.extend(references.summons);
                }
            }
            while let Some(model_id) = models.pop_front() {
                if !seen_models.insert(model_id) {
                    continue;
                }
                skills.extend(monster_model_skills(db, model_id));
            }
            while let Some(summoned_id) = summons.pop_front() {
                if !seen_summons.insert(summoned_id) {
                    continue;
                }
                skills.extend(crate::catalog::summoned_unique_skills(db, summoned_id));
            }
        }
    }

    fn index_assassination_stack_grants(&mut self, db: &GameDB) {
        for buff in db.skill_buff.iter() {
            for raw in buff.features.split('|') {
                let Some(feature) =
                    crate::engine::skill::buff_act::registry::resolve_feature(Some(db), raw)
                else {
                    continue;
                };
                let Some(definition) = feature.definition.filter(|definition| {
                    definition.kind
                        == crate::engine::skill::buff_act::registry::BuffActKind::BeAttackedAssassinate
                }) else {
                    continue;
                };
                let [_, _, _, mappings @ ..] = feature.values.as_slice() else {
                    continue;
                };
                for pair in mappings.chunks_exact(2) {
                    let grant = (buff.id, definition.key);
                    let grants = self
                        .assassination_stack_grants
                        .entry((pair[0], pair[1]))
                        .or_default();
                    if !grants.contains(&grant) {
                        grants.push(grant);
                    }
                }
            }
        }
    }

    pub fn extend_roots_and_warn(
        &mut self,
        db: &GameDB,
        skills: impl IntoIterator<Item = i32>,
        buffs: impl IntoIterator<Item = i32>,
    ) {
        let existing = self.effects.keys().copied().collect::<HashSet<_>>();
        let existing_buffs = self.reachable_buffs.clone();
        self.extend_roots(db, skills, buffs);
        self.warn_unsupported_matching(|effect_id| !existing.contains(&effect_id));
        self.warn_unsupported_buffs(db, |buff_id| !existing_buffs.contains(&buff_id));
    }

    pub(super) fn insert_configured_effect(
        &mut self,
        db: &GameDB,
        row: &config::skill_effect::SkillEffect,
    ) -> crate::engine::skill::rule::RuleReferences {
        let mut references = crate::engine::skill::rule::RuleReferences::default();
        let mut slots = Vec::new();
        for (index, (behavior, target, condition, condition_target, limit, round_limit)) in
            row_slots(row).into_iter().enumerate()
        {
            if behavior.trim().is_empty() {
                continue;
            }
            match parse_slot_with_passive(
                db,
                RawSlot {
                    behavior,
                    target,
                    condition,
                    condition_target,
                    logic_target: &row.logic_target,
                    limit,
                    round_limit,
                },
                row.r#type == 1,
            ) {
                Ok(mut slot) => {
                    slot.behavior.effect_id = row.id;
                    slot.behavior.slot = index as u8 + 1;
                    if let Some(definition) =
                        crate::engine::skill::behavior::registry::find(&slot.behavior)
                    {
                        let found = (definition.references)(&slot.behavior);
                        for &summoned_id in &found.summons {
                            self.record_missing_summoned(
                                db,
                                row.id,
                                index as u8 + 1,
                                behavior,
                                &slot.behavior,
                                summoned_id,
                            );
                        }
                        references.skills.extend(found.skills);
                        references.buffs.extend(found.buffs);
                        references.models.extend(found.models);
                        references.summons.extend(found.summons);
                    }
                    if slot.behavior.spec.kind == BehaviorKind::NotifyUpgradeHero {
                        let found =
                            hero_upgrade_references(db, slot.behavior.arg(0).unwrap_or_default());
                        references.skills.extend(found.skills);
                        references.buffs.extend(found.buffs);
                    }
                    slots.push(slot);
                }
                Err(error @ (SlotParseError::Behavior | SlotParseError::BehaviorConfig(_))) => {
                    let mut issue = rule_issue(db, row.id, index as u8 + 1, behavior);
                    if let SlotParseError::BehaviorConfig(error) = error {
                        issue.reason = match error {
                            BehaviorConfigError::MalformedCondition => {
                                issue.raw = condition.to_owned();
                                RuleIssueReason::MalformedCondition
                            }
                            BehaviorConfigError::MissingBuff => RuleIssueReason::MissingBuff,
                            BehaviorConfigError::Unsupported => {
                                RuleIssueReason::UnsupportedBehavior
                            }
                        };
                    }
                    self.issues.entry(row.id).or_default().push(issue);
                }
                Err(SlotParseError::StandaloneCondition {
                    condition: key,
                    required,
                }) => {
                    let mut issue = rule_issue(db, row.id, index as u8 + 1, behavior);
                    issue.reason = RuleIssueReason::StandaloneConditionRequired {
                        condition: key,
                        required,
                    };
                    issue.raw = condition.to_owned();
                    self.issues.entry(row.id).or_default().push(issue);
                }
                Err(SlotParseError::UnsupportedCondition {
                    condition: key,
                    reason,
                }) => {
                    self.issues.entry(row.id).or_default().push(RuleIssue {
                        effect_id: row.id,
                        slot: index as u8 + 1,
                        opcode: Some(key.opcode),
                        type_name: Some(key.type_name.to_owned()),
                        raw: condition.to_owned(),
                        reason,
                    });
                }
                Err(SlotParseError::Target {
                    raw,
                    opcode,
                    type_name,
                }) => {
                    self.issues.entry(row.id).or_default().push(target_issue(
                        row.id,
                        index as u8 + 1,
                        raw,
                        Some(opcode),
                        Some(type_name),
                    ));
                }
            }
        }
        super::super::slot_order::bind_after_damage_grants(&mut slots);
        let logic_target = parse_target(&row.logic_target)
            .and_then(crate::engine::skill::target::resolve::compile_logic_target);
        if let Some(target) = &logic_target {
            super::super::delegated_ultimate::bind_reward(&mut slots, target);
        }
        let effect = ParsedSkillEffect {
            skill_id: row.id,
            slots,
        };
        self.insert(effect);
        self.insert_effect_tag(row.id, row.effect_tag);
        if let Some(target) = logic_target {
            self.logic_targets.insert(row.id, target);
        } else {
            self.issues.entry(row.id).or_default().push(target_issue(
                row.id,
                0,
                row.logic_target.clone(),
                None,
                None,
            ));
        }
        self.insert_damage_rate(row.id, row.damage_rate);
        self.skill_types.insert(row.id, row.r#type);
        self.skill_effect_types
            .insert(row.id, row.skill_effect_type);
        self.extra_kinds.insert(row.id, row.is_extra);
        self.big_skill_points.insert(row.id, row.big_skill_point);
        self.big_skills.insert(row.id, row.is_big_skill != 0);
        self.target_limits.insert(row.id, row.target_limit);
        references
    }

    fn record_missing_summoned(
        &mut self,
        db: &GameDB,
        effect_id: i32,
        slot: u8,
        raw: &str,
        behavior: &ParsedBehavior,
        summoned_id: i32,
    ) {
        if db.summoned.get(summoned_id).is_some() {
            return;
        }
        self.issues.entry(effect_id).or_default().push(RuleIssue {
            effect_id,
            slot,
            opcode: Some(behavior.spec.key.opcode),
            type_name: Some(behavior.spec.key.type_name.to_owned()),
            raw: raw.to_owned(),
            reason: RuleIssueReason::MissingSummoned,
        });
    }

    fn warn_unsupported(&self, db: &GameDB) {
        self.warn_unsupported_matching(|_| true);
        self.warn_unsupported_buffs(db, |_| true);
    }

    fn warn_unsupported_matching(&self, include: impl Fn(i32) -> bool) {
        for (&effect_id, issues) in &self.issues {
            if !include(effect_id) {
                continue;
            }
            for issue in issues {
                if issue.reason.unsupported_condition().is_some() {
                    tracing::warn!(
                        skill_effect_id = issue.effect_id,
                        slot = issue.slot,
                        condition_opcode = ?issue.opcode,
                        condition_type = ?issue.type_name,
                        reason = ?issue.reason,
                        "unsupported condition route in current battle"
                    );
                    continue;
                }
                tracing::warn!(
                    skill_effect_id = issue.effect_id,
                    slot = issue.slot,
                    behavior_opcode = ?issue.opcode,
                    behavior_type = ?issue.type_name,
                    reason = ?issue.reason,
                    "unsupported behavior in current battle"
                );
            }
        }

        for effect in self.effects.values().map(|entry| &entry.parsed) {
            if !include(effect.skill_id) {
                continue;
            }
            for (index, slot) in effect.slots.iter().enumerate() {
                let slot_number = index + 1;
                if crate::engine::skill::behavior::registry::find(&slot.behavior).is_none() {
                    tracing::warn!(
                        skill_effect_id = effect.skill_id,
                        slot = slot_number,
                        behavior_opcode = slot.behavior.spec.key.opcode,
                        behavior_type = %slot.behavior.spec.key.type_name,
                        "unregistered behavior in current battle"
                    );
                } else if !crate::engine::skill::behavior::is_supported(&slot.behavior) {
                    tracing::warn!(
                        skill_effect_id = effect.skill_id,
                        slot = slot_number,
                        behavior_opcode = slot.behavior.spec.key.opcode,
                        behavior_type = %slot.behavior.spec.key.type_name,
                        arguments = ?slot.behavior.args,
                        "unsupported behavior arguments in current battle"
                    );
                } else if !crate::engine::skill::behavior::is_slot_supported(slot) {
                    tracing::warn!(
                        skill_effect_id = effect.skill_id,
                        slot = slot_number,
                        behavior_opcode = slot.behavior.spec.key.opcode,
                        behavior_type = %slot.behavior.spec.key.type_name,
                        "unsupported behavior route in current battle"
                    );
                } else if !crate::engine::skill::behavior::has_destination(&slot.behavior) {
                    tracing::warn!(
                        skill_effect_id = effect.skill_id,
                        slot = slot_number,
                        behavior_opcode = slot.behavior.spec.key.opcode,
                        behavior_type = %slot.behavior.spec.key.type_name,
                        "behavior has no runtime destination in current battle"
                    );
                }

                if let Err(error) = &slot.compiled_route {
                    tracing::warn!(
                        skill_effect_id = effect.skill_id,
                        slot = slot_number,
                        ?error,
                        "unsupported condition route in current battle"
                    );
                }
                warn_unsupported_conditions(effect.skill_id, slot_number, &slot.conditions);
                for gap in crate::engine::skill::behavior::magic_circle::opposing_array_route_gaps(
                    &slot.behavior,
                    self,
                ) {
                    tracing::warn!(
                        deploying_effect_id = effect.skill_id,
                        deploying_slot = slot.behavior.slot,
                        field_id = gap.field_id,
                        skill_id = gap.skill_id,
                        skill_effect_id = gap.effect_id,
                        slot = gap.slot.behavior.slot,
                        behavior_opcode = gap.slot.behavior.spec.key.opcode,
                        behavior_type = %gap.slot.behavior.spec.key.type_name,
                        behavior_args = ?gap.slot.behavior.raw_args,
                        conditions = ?gap.slot.conditions,
                        condition_target = ?gap.slot.condition_target,
                        behavior_target = ?gap.slot.target,
                        condition_opcode = gap.key.opcode,
                        condition_type = gap.key.type_name,
                        driver = ?gap.driver,
                        "UnsupportedOpposingArrayRoute"
                    );
                }
            }
        }
    }

    fn warn_unsupported_buffs(&self, db: &GameDB, include: impl Fn(i32) -> bool) {
        for &buff_id in &self.reachable_buffs {
            if !include(buff_id) {
                continue;
            }
            let Some(buff) = db.skill_buff.get(buff_id) else {
                continue;
            };
            if let Ok(policy) = crate::engine::manager::buff::BuffPolicy::try_for_buff_id(buff_id)
                && policy.lifetime.duration > 0
                && !crate::engine::skill::buff_act::effect_time::supports_duration_policy(
                    policy.lifetime.take_stage,
                )
                && !crate::engine::skill::buff_act::registry::owns_buff_duration(
                    db,
                    &buff.features,
                    policy.lifetime.take_stage,
                )
            {
                tracing::warn!(
                    buff_id,
                    duration = policy.lifetime.duration,
                    take_stage = policy.lifetime.take_stage,
                    "unsupported buff duration stage in current battle"
                );
            }
            for raw in buff
                .features
                .split('|')
                .map(str::trim)
                .filter(|raw| !raw.is_empty())
            {
                let Some(feature) =
                    crate::engine::skill::buff_act::registry::resolve_feature(Some(db), raw)
                else {
                    tracing::warn!(buff_id, raw, "malformed buff act in current battle");
                    continue;
                };
                let Some(act_id) = feature.act_id else {
                    tracing::warn!(buff_id, raw, "malformed buff act in current battle");
                    continue;
                };
                let Some(act) = db.buff_act.get(act_id) else {
                    if db.skill_buff.get(act_id).is_none() {
                        tracing::warn!(buff_id, act_id, raw, "missing buff act in current battle");
                    }
                    continue;
                };
                let definition =
                    crate::engine::skill::buff_act::registry::find(act.id, &act.r#type);
                if definition.is_none() {
                    tracing::warn!(
                        buff_id,
                        act_id = act.id,
                        act_type = %act.r#type,
                        effect_time = act.effect_time,
                        raw,
                        "unregistered buff act in current battle"
                    );
                } else if feature.is_malformed() {
                    tracing::warn!(
                        buff_id,
                        act_id = act.id,
                        act_type = %act.r#type,
                        raw,
                        "malformed buff act arguments in current battle"
                    );
                } else if definition
                    .is_some_and(|definition| !definition.supports_carrier(db, buff))
                {
                    tracing::warn!(
                        buff_id,
                        act_id = act.id,
                        act_type = %act.r#type,
                        raw,
                        "unsupported buff act carrier in current battle"
                    );
                } else if crate::engine::skill::buff_act::registry::destination_for_feature(
                    Some(db),
                    &feature,
                )
                .is_none()
                {
                    tracing::warn!(
                        buff_id,
                        act_id = act.id,
                        act_type = %act.r#type,
                        effect_time = act.effect_time,
                        raw,
                        "buff act has no semantic consumer in current battle"
                    );
                }
            }
        }
    }
}

fn hero_upgrade_references(
    db: &GameDB,
    upgrade_id: i32,
) -> crate::engine::skill::rule::RuleReferences {
    let mut references = crate::engine::skill::rule::RuleReferences::default();
    let Some(upgrade) = db.hero_upgrade.get(upgrade_id) else {
        return references;
    };

    for option_id in numeric_ids(&upgrade.options) {
        let Some(option) = db.hero_upgrade_options.get(option_id) else {
            continue;
        };
        references
            .skills
            .extend(numeric_ids(&option.replace_skill_group1));
        references
            .skills
            .extend(numeric_ids(&option.replace_skill_group2));
        references
            .skills
            .extend((option.replace_big_skill > 0).then_some(option.replace_big_skill));
        references
            .skills
            .extend(numeric_ids(&option.replace_passive_skill));
        references
            .skills
            .extend(numeric_ids(&option.add_passive_skill));
        references.buffs.extend(numeric_ids(&option.add_buff));
    }

    references
}

fn warn_unsupported_conditions(
    effect_id: i32,
    slot: usize,
    conditions: &[crate::engine::skill::condition::ParsedCondition],
) {
    for condition in conditions {
        match &condition.kind {
            ParsedConditionKind::Unsupported(reason) => tracing::warn!(
                skill_effect_id = effect_id,
                slot,
                condition_opcode = condition.opcode,
                condition_type = %condition.type_name,
                %reason,
                "unsupported condition in current battle"
            ),
            ParsedConditionKind::Any(groups) => {
                for group in groups {
                    warn_unsupported_conditions(effect_id, slot, group);
                }
            }
            ParsedConditionKind::Not(inner) => {
                let nested = crate::engine::skill::condition::ParsedCondition {
                    opcode: condition.opcode,
                    type_name: condition.type_name.clone(),
                    kind: *inner.clone(),
                    raw_args: condition.raw_args.clone(),
                };
                warn_unsupported_conditions(effect_id, slot, std::slice::from_ref(&nested));
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_argument_legacy_progress_initializers_are_supported_and_malformed_blocks() {
        crate::test_support::init_config();
        let db = crate::test_support::game_data();
        let mut catalog = SkillEffectCatalog::default();

        for effect_id in [823000201, 104332241] {
            catalog.insert_configured_effect(db, db.skill_effect.get(effect_id).unwrap());
            assert!(
                catalog
                    .issues(effect_id)
                    .iter()
                    .all(|issue| issue.slot != 1),
                "expected 2-arg ProgressInit slot 1 on {effect_id} to be supported"
            );
        }

        catalog.insert_configured_effect(db, db.skill_effect.get(823500201).unwrap());
        let issue = catalog
            .issues(823500201)
            .iter()
            .find(|issue| issue.slot == 1)
            .unwrap();
        assert_eq!(issue.opcode, Some(60106));
        assert_eq!(issue.reason, RuleIssueReason::UnsupportedBehavior);
        assert!(!issue.reason.is_blocking());

        let mut malformed = db.skill_effect.get(823500201).unwrap().clone();
        malformed.behavior1.push('#');
        let mut catalog = SkillEffectCatalog::default();
        catalog.insert_configured_effect(db, &malformed);
        let [issue] = catalog.issues(malformed.id) else {
            panic!("expected one malformed initializer issue");
        };
        assert_eq!(issue.reason, RuleIssueReason::MalformedBehavior);
        assert!(issue.reason.is_blocking());
    }

    #[test]
    fn legacy_progress_admits_own_death_gain_and_expiry_clear() {
        crate::test_support::init_config();
        let db = crate::test_support::game_data();
        let mut catalog = SkillEffectCatalog::default();

        let defeat = db.skill_effect.get(9260008).unwrap();
        catalog.insert_configured_effect(db, defeat);
        assert!(catalog.issues(defeat.id).is_empty());
        assert_eq!(catalog.get(defeat.id).unwrap().slots.len(), 1);

        let mut all_enemies = defeat.clone();
        all_enemies.behavior_target1 = "202".to_owned();
        let mut targets_catalog = SkillEffectCatalog::default();
        targets_catalog.insert_configured_effect(db, &all_enemies);
        let [issue] = targets_catalog.issues(defeat.id) else {
            panic!("expected the multi-target scalar gain to be unsupported");
        };
        assert_eq!(issue.reason, RuleIssueReason::UnsupportedBehavior);
        assert!(!issue.reason.is_blocking());

        for (effect_id, slot) in [(9260005, 3), (9260006, 1)] {
            let row = db.skill_effect.get(effect_id).unwrap();
            catalog.insert_configured_effect(db, row);
            let effect = catalog.get(effect_id).unwrap();
            assert!(effect.slots.iter().any(|rule| rule.behavior.slot == slot));
            assert!(
                !catalog
                    .issues(effect_id)
                    .iter()
                    .any(|issue| issue.slot == slot)
            );
        }

        for (effect_id, slot) in [(104331023, 1), (104332231, 1), (104332431, 1)] {
            let row = db.skill_effect.get(effect_id).unwrap();
            catalog.insert_configured_effect(db, row);
            let effect = catalog.get(effect_id).unwrap();
            assert!(effect.slots.iter().any(|rule| rule.behavior.slot == slot));
            assert!(
                !catalog
                    .issues(effect_id)
                    .iter()
                    .any(|issue| issue.slot == slot)
            );
        }

        let (effect_id, slot) = (823500202, 1);
        let row = db.skill_effect.get(effect_id).unwrap();
        catalog.insert_configured_effect(db, row);
        let issue = catalog
            .issues(effect_id)
            .iter()
            .find(|issue| issue.slot == slot)
            .unwrap();
        assert_eq!(issue.opcode, Some(60107));
        assert_eq!(issue.reason, RuleIssueReason::UnsupportedBehavior);
        assert!(!issue.reason.is_blocking());
    }

    #[test]
    fn missing_team_moxie_buff_is_a_blocking_catalog_issue() {
        crate::test_support::init_config();
        let db = crate::test_support::game_data();
        let mut effect = db.skill_effect.get(312101412).unwrap().clone();
        assert!(db.skill_buff.get(i32::MAX).is_none());
        effect.behavior4 = format!("60203#{}", i32::MAX);
        let mut catalog = SkillEffectCatalog::default();
        catalog.insert_configured_effect(db, &effect);

        let [issue] = catalog.issues(effect.id) else {
            panic!("expected one missing-buff issue");
        };
        assert_eq!(issue.opcode, Some(60203));
        assert_eq!(issue.reason, RuleIssueReason::MissingBuff);
        assert!(issue.reason.is_blocking());
    }

    #[test]
    fn missing_summoned_reference_is_a_blocking_catalog_issue() {
        crate::test_support::init_config();
        let mut catalog = SkillEffectCatalog::default();
        let behavior = ParsedBehavior::new(40009, "AddSummoned", vec![i32::MAX, 1, 1]);

        catalog.record_missing_summoned(
            crate::test_support::game_data(),
            123,
            2,
            "40009#2147483647#1#1",
            &behavior,
            i32::MAX,
        );

        let [issue] = catalog.issues(123) else {
            panic!("expected one missing-summoned issue");
        };
        assert_eq!(issue.reason, RuleIssueReason::MissingSummoned);
        assert!(issue.reason.is_blocking());
    }
}
