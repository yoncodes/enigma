use std::collections::{HashMap, HashSet, VecDeque};

use config::GameDB;
use sonettobuf::Fight;

use crate::engine::{
    event::{kind::EventKind, subscription::SubscriptionKey},
    skill::{
        behavior::classify::{BehaviorKind, BehaviorSpec},
        condition::{ParsedConditionKind, parse_conditions, query},
        effect::slot::{ParsedBehavior, ParsedSkillEffect, RuleLimitOwner, SkillEffectSlot},
        rule::DefinitionKey,
        target::TargetRequest,
    },
};

type SubscriptionLanes =
    Result<Vec<(usize, SubscriptionKey)>, crate::engine::skill::rule::route::RouteError>;

#[derive(Debug, Clone)]
struct CatalogEffect {
    parsed: ParsedSkillEffect,
    subscriptions: Option<SubscriptionLanes>,
}

#[derive(Debug, Clone, Default)]
pub struct SkillEffectCatalog {
    effects: HashMap<i32, CatalogEffect>,
    preparation_observers: HashSet<i32>,
    team_buff_layer_observers: HashMap<i32, Vec<i32>>,
    aliases: HashMap<i32, i32>,
    effect_tags: HashMap<i32, i32>,
    logic_targets: HashMap<i32, TargetRequest>,
    damage_rates: HashMap<i32, i32>,
    skill_types: HashMap<i32, i32>,
    skill_effect_types: HashMap<i32, i32>,
    extra_kinds: HashMap<i32, i32>,
    big_skill_points: HashMap<i32, i32>,
    big_skills: HashMap<i32, bool>,
    target_limits: HashMap<i32, i32>,
    reinforced_skills: HashMap<i32, i32>,
    reachable_buffs: HashSet<i32>,
    assassination_stack_grants: std::collections::BTreeMap<(i32, i32), Vec<(i32, DefinitionKey)>>,
    issues: HashMap<i32, Vec<RuleIssue>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleIssue {
    pub effect_id: i32,
    pub slot: u8,
    pub opcode: Option<i32>,
    pub type_name: Option<String>,
    pub raw: String,
    pub reason: RuleIssueReason,
}

#[repr(i32)]
pub(crate) enum SkillEffectTag {
    RealityDamage = 1,
    MentalDamage = 2,
    Debuff = 3,
    Buff = 4,
    CounterSpell = 5,
    Heal = 6,
    Channel = 9,
    Device = 14,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuleIssueReason {
    MalformedBehavior,
    MalformedCondition,
    MalformedTarget,
    MissingBehavior,
    MissingBuff,
    MissingSummoned,
    UnsupportedConditionBehavior {
        condition: DefinitionKey,
        required: DefinitionKey,
    },
    MissingConditionDriver {
        condition: DefinitionKey,
        event: EventKind,
    },
    StandaloneConditionRequired {
        condition: DefinitionKey,
        required: DefinitionKey,
    },
    UnsupportedBehavior,
}

impl RuleIssueReason {
    pub const fn is_blocking(self) -> bool {
        !matches!(self, Self::UnsupportedBehavior) && self.unsupported_condition().is_none()
    }

    pub const fn unsupported_condition(self) -> Option<(DefinitionKey, &'static str)> {
        match self {
            Self::MissingConditionDriver { condition, .. } => {
                Some((condition, "missing required event driver"))
            }
            Self::UnsupportedConditionBehavior { condition, .. } => {
                Some((condition, "unsupported behavior context"))
            }
            _ => None,
        }
    }

    pub(crate) const fn is_condition_error(self) -> bool {
        matches!(
            self,
            Self::MalformedCondition | Self::StandaloneConditionRequired { .. }
        )
    }
}

impl SkillEffectCatalog {
    pub fn insert(&mut self, effect: ParsedSkillEffect) {
        let observes_preparation = effect.slots.iter().any(|slot| {
            crate::engine::skill::behavior::is_slot_supported(slot)
                && slot.compiled_subscriptions().is_ok_and(|keys| {
                    keys.iter()
                        .any(|key| key.event == EventKind::SkillEffectsPrepared)
                })
        });
        if observes_preparation {
            self.preparation_observers.insert(effect.skill_id);
        } else {
            self.preparation_observers.remove(&effect.skill_id);
        }
        let subscriptions =
            config::configs::try_get().map(|_| Self::compile_subscription_lanes(&effect));
        let team_buff_layers = effect
            .slots
            .iter()
            .filter_map(|slot| {
                let [condition] = slot.conditions.as_slice() else {
                    return None;
                };
                let ParsedConditionKind::AccTeamEnemyBuffLayers { type_id, .. } = condition.kind
                else {
                    return None;
                };
                slot.compiled_subscriptions()
                    .is_ok_and(|keys| {
                        keys.iter()
                            .any(|key| key.event == EventKind::TeamBuffLayersSettled)
                    })
                    .then_some(type_id)
            })
            .collect::<Vec<_>>();
        if team_buff_layers.is_empty() {
            self.team_buff_layer_observers.remove(&effect.skill_id);
        } else {
            self.team_buff_layer_observers
                .insert(effect.skill_id, team_buff_layers);
        }
        self.effects.insert(
            effect.skill_id,
            CatalogEffect {
                parsed: effect,
                subscriptions,
            },
        );
    }

    pub(crate) fn has_preparation_observers(&self) -> bool {
        !self.preparation_observers.is_empty()
    }

    pub(crate) fn observes_team_buff_layers(&self) -> bool {
        !self.team_buff_layer_observers.is_empty()
    }

    pub(crate) fn tracks_team_buff_layers(&self, type_id: i32) -> bool {
        self.team_buff_layer_observers
            .values()
            .any(|types| types.contains(&type_id))
    }

    #[cfg(test)]
    pub(crate) fn insert_issue(&mut self, skill_id: i32, issue: RuleIssue) {
        self.issues.entry(skill_id).or_default().push(issue);
    }

    pub fn insert_alias(&mut self, skill_id: i32, effect_id: i32) {
        self.aliases.insert(skill_id, effect_id);
    }

    pub fn reinforced_skill(&self, skill_id: i32) -> Option<i32> {
        self.reinforced_skills.get(&skill_id).copied()
    }

    pub fn insert_effect_tag(&mut self, effect_id: i32, effect_tag: i32) {
        self.effect_tags.insert(effect_id, effect_tag);
    }

    pub fn insert_logic_target(&mut self, effect_id: i32, logic_target: i32) {
        self.logic_targets.insert(
            effect_id,
            TargetRequest {
                code: logic_target,
                raw: Vec::new(),
            },
        );
    }

    pub fn insert_damage_rate(&mut self, effect_id: i32, damage_rate: i32) {
        self.damage_rates.insert(effect_id, damage_rate);
    }

    pub fn insert_extra_kind(&mut self, effect_id: i32, extra_kind: i32) {
        self.extra_kinds.insert(effect_id, extra_kind);
    }

    pub fn get(&self, skill_id: i32) -> Option<&ParsedSkillEffect> {
        self.entry(skill_id).map(|entry| &entry.parsed)
    }

    fn entry(&self, skill_id: i32) -> Option<&CatalogEffect> {
        self.aliases
            .get(&skill_id)
            .and_then(|effect_id| self.effects.get(effect_id))
            .or_else(|| self.effects.get(&skill_id))
    }

    pub(crate) fn rule_limit_owner(&self, skill_id: i32, slot_index: usize) -> RuleLimitOwner {
        let Some(effect) = self.get(skill_id) else {
            return RuleLimitOwner::from_slot(slot_index);
        };
        let Some(slot) = effect.slots.get(slot_index) else {
            return RuleLimitOwner::from_slot(slot_index);
        };
        if slot.limit <= 0 && slot.round_limit <= 0 {
            return RuleLimitOwner::from_slot(slot_index);
        }
        let Some(threshold) = alternative_life_less_threshold(slot) else {
            return RuleLimitOwner::from_slot(slot_index);
        };
        let owner = effect.slots[..slot_index]
            .iter()
            .position(|candidate| {
                candidate.limit == slot.limit
                    && candidate.round_limit == slot.round_limit
                    && candidate.behavior.spec == slot.behavior.spec
                    && candidate.behavior.args == slot.behavior.args
                    && candidate.behavior.raw_args == slot.behavior.raw_args
                    && candidate.behavior.config_effect == slot.behavior.config_effect
                    && candidate.condition_target == slot.condition_target
                    && candidate.target == slot.target
                    && candidate.target_from_condition == slot.target_from_condition
                    && alternative_life_less_threshold(candidate) == Some(threshold)
            })
            .unwrap_or(slot_index);
        RuleLimitOwner::from_slot(owner)
    }

    pub fn random_self_conduit_ex_point_skills(&self) -> Vec<(i32, i32)> {
        let mut skills = self
            .effects
            .values()
            .map(|entry| &entry.parsed)
            .filter_map(|effect| {
                effect.slots.iter().find_map(|slot| {
                    let definition =
                        crate::engine::skill::behavior::registry::find(&slot.behavior)?;
                    if definition.kind != BehaviorKind::AddConduitExPoint
                        || slot.target.code
                            != crate::engine::skill::target::request::SOURCE_TARGET_CODE
                    {
                        return None;
                    }
                    query::find(&slot.conditions, &query::is_random)
                        .map(|random| (effect.skill_id, random.opcode))
                })
            })
            .collect::<Vec<_>>();
        skills.sort_unstable();
        skills
    }

    pub fn incantation_chance_grant(&self, skill_id: i32) -> Option<(i32, i32)> {
        let [slot] = self.get(skill_id)?.slots.as_slice() else {
            return None;
        };
        if !self.issues(skill_id).is_empty()
            || !slot
                .compiled_route
                .as_ref()
                .is_ok_and(|route| route.branches.len() == 1)
            || !crate::engine::skill::behavior::is_slot_supported(slot)
            || slot.behavior.spec.kind != BehaviorKind::AddBuff
            || slot.target.code != crate::engine::skill::target::request::SOURCE_TARGET_CODE
            || slot.target_from_condition
        {
            return None;
        }
        query::find(&slot.conditions, &|condition| {
            matches!(
                condition.kind,
                ParsedConditionKind::ActiveUseSkill {
                    scope: crate::engine::skill::condition::parse::ActiveUseScope::Incantation,
                    ..
                }
            )
        })?;
        let random = query::find(&slot.conditions, &|condition| {
            matches!(
                condition.kind,
                ParsedConditionKind::Rouge2AttributeRandom { .. }
            )
        })?;
        let buff_id = slot.behavior.arg(0).filter(|id| *id > 0)?;
        Some((random.opcode, buff_id))
    }

    // (skill, random opcode, mark) for "active non-Ultimate cast, chance to add a mark" reactions.
    pub fn active_use_chance_marks(&self) -> Vec<(i32, i32, i32)> {
        let mut marks = self
            .effects
            .values()
            .map(|entry| &entry.parsed)
            .filter_map(|effect| {
                effect.slots.iter().find_map(|slot| {
                    query::find(&slot.conditions, &|condition| {
                        matches!(
                            condition.kind,
                            ParsedConditionKind::ActiveUseSkill { slot: 4, .. }
                        )
                    })?;
                    let random = query::find(&slot.conditions, &query::is_random)?;
                    if slot.behavior.spec.kind != BehaviorKind::AddBuff {
                        return None;
                    }
                    let buff_id = slot.behavior.arg(0).filter(|id| *id > 0)?;
                    Some((effect.skill_id, random.opcode, buff_id))
                })
            })
            .collect::<Vec<_>>();
        marks.sort_unstable();
        marks
    }

    pub fn round_end_ultimate_chance(&self, skill_id: i32) -> Option<i32> {
        self.round_end_ultimate_check(skill_id)
            .map(|(_, opcode)| opcode)
    }

    pub(crate) fn round_end_ultimate_check(&self, skill_id: i32) -> Option<(i32, i32)> {
        use crate::engine::skill::condition::registry::ROUND_END_ROUGE2_CHANCE_KEY;

        let [slot] = self.get(skill_id)?.slots.as_slice() else {
            return None;
        };
        let subscriptions = slot.compiled_subscriptions().ok()?;
        let [subscription] = subscriptions.as_slice() else {
            return None;
        };
        if !self.issues(skill_id).is_empty()
            || slot.behavior.spec.kind != BehaviorKind::FreeUltimate
            || subscription.event != EventKind::RoundEndEntitySettlement
            || slot.target.code != crate::engine::skill::target::request::SOURCE_TARGET_CODE
        {
            return None;
        }
        let tag = query::find(&slot.conditions, &|condition| {
            matches!(condition.kind, ParsedConditionKind::RoundEndUltimateTag(_))
        })?;
        let ParsedConditionKind::RoundEndUltimateTag(tag) = tag.kind else {
            return None;
        };
        let chance = query::find(&slot.conditions, &|condition| {
            ROUND_END_ROUGE2_CHANCE_KEY.matches(condition.opcode, &condition.type_name)
                && query::is_random(condition)
        })?;
        Some((tag, chance.opcode))
    }

    pub fn is_ultimate_repeat(&self, skill_id: i32) -> bool {
        use crate::engine::skill::behavior::use_skill::ultimate_repeat::UltimateRepeat;

        let Some(effect) = self.get(skill_id) else {
            return false;
        };
        let [slot] = effect.slots.as_slice() else {
            return false;
        };
        self.issues(skill_id).is_empty() && UltimateRepeat::from_slot(slot).is_some()
    }

    pub fn random_shown_cast_skills(&self) -> Vec<(i32, i32)> {
        let mut skills = self
            .effects
            .values()
            .map(|entry| &entry.parsed)
            .filter_map(|effect| {
                effect.slots.iter().find_map(|slot| {
                    query::find(&slot.conditions, &|condition| {
                        crate::engine::skill::condition::registry::find_key(
                            condition.opcode,
                            &condition.type_name,
                        )
                        .is_some_and(|definition| definition.shows_empty_cast)
                    })?;
                    query::find(&slot.conditions, &query::is_random)
                        .map(|random| (effect.skill_id, random.opcode))
                })
            })
            .collect::<Vec<_>>();
        skills.sort_unstable();
        skills
    }

    pub fn random_skill_choice_references(&self, skill_id: i32) -> Vec<i32> {
        let Some(effect) = self.get(skill_id) else {
            return Vec::new();
        };
        effect
            .slots
            .iter()
            .filter_map(|slot| {
                let definition = crate::engine::skill::behavior::registry::find(&slot.behavior)?;
                matches!(
                    definition.kind,
                    BehaviorKind::RandomUseSkill | BehaviorKind::RemoveBuffUseSkill
                )
                .then(|| (definition.references)(&slot.behavior).skills)
            })
            .flatten()
            .collect()
    }

    pub fn crystal_reuse_references(&self, skill_id: i32) -> Vec<i32> {
        let Some(effect) = self.get(skill_id) else {
            return Vec::new();
        };
        effect
            .slots
            .iter()
            .filter_map(|slot| {
                let definition = crate::engine::skill::behavior::registry::find(&slot.behavior)?;
                (definition.kind == BehaviorKind::CrystalReuse
                    && definition
                        .supports
                        .is_none_or(|supports| supports(&slot.behavior)))
                .then(|| (definition.references)(&slot.behavior).skills)
            })
            .flatten()
            .collect()
    }

    pub fn direct_skill_target_code_for_child(
        &self,
        skill_id: i32,
        child_skill_id: i32,
    ) -> Option<i32> {
        let mut target_codes = self.get(skill_id)?.slots.iter().filter_map(|slot| {
            let definition = crate::engine::skill::behavior::registry::find(&slot.behavior)?;
            (definition.kind == BehaviorKind::DirectUseSkill
                && (definition.references)(&slot.behavior)
                    .skills
                    .contains(&child_skill_id))
            .then_some(slot.target.code)
        });
        let target_code = target_codes.next()?;
        target_codes
            .all(|candidate| candidate == target_code)
            .then_some(target_code)
    }

    pub fn effect_tag(&self, skill_id: i32) -> i32 {
        let effect_id = self.aliases.get(&skill_id).copied().unwrap_or(skill_id);
        self.effect_tags
            .get(&effect_id)
            .copied()
            .unwrap_or_default()
    }

    pub fn is_attack(&self, skill_id: i32) -> bool {
        self.damage_rate(skill_id) > 0
            || matches!(
                self.effect_tag(skill_id),
                tag if tag == SkillEffectTag::RealityDamage as i32
                    || tag == SkillEffectTag::MentalDamage as i32
            )
    }

    pub fn grants_resource_on_card_play(&self, skill_id: i32) -> bool {
        !self.prepares_action_queue(skill_id)
    }

    pub(crate) fn prepares_action_queue(&self, skill_id: i32) -> bool {
        self.get(skill_id).is_some_and(|effect| {
            effect.slots.iter().any(|slot| {
                crate::engine::skill::behavior::registry::find(&slot.behavior).is_some_and(
                    |definition| {
                        definition.card_play_role
                            == crate::engine::skill::behavior::registry::CardPlayRole::QueuePreparation
                    },
                )
            })
        })
    }

    pub fn is_assassinate(&self, skill_id: i32) -> bool {
        self.get(skill_id).is_some_and(|effect| {
            effect.slots.iter().any(|slot| {
                crate::engine::skill::behavior::registry::find(&slot.behavior)
                    .is_some_and(|definition| definition.kind == BehaviorKind::Assassinate)
            })
        })
    }

    pub fn is_interval(&self, skill_id: i32) -> bool {
        self.get(skill_id).is_some_and(|effect| {
            effect
                .slots
                .iter()
                .any(|slot| slot.behavior.spec.kind == BehaviorKind::StopConduitSkill)
        })
    }

    pub(crate) fn assassination_stack_grants(
        &self,
        field_buff_id: i32,
    ) -> impl Iterator<Item = (i32, i32, DefinitionKey)> + '_ {
        self.assassination_stack_grants
            .iter()
            .filter(move |((field, _), _)| *field == field_buff_id)
            .flat_map(|((_, active), grants)| {
                grants
                    .iter()
                    .map(move |&(buff_id, key)| (*active, buff_id, key))
            })
    }

    pub fn logic_target(&self, skill_id: i32) -> i32 {
        self.logic_request(skill_id).code
    }

    pub(crate) fn delegated_ultimate_target(&self, skill_id: i32) -> Option<&TargetRequest> {
        use crate::engine::skill::{
            condition::none::NoneMode, effect::delegated_ultimate, target::TargetResolver,
        };

        let request = self.logic_request(skill_id);
        (TargetResolver::is_highest_moxie(request)
            && self.get(skill_id)?.slots.iter().any(|slot| {
                delegated_ultimate::is_cast_slot(slot)
                    && matches!(
                        slot.conditions.as_slice(),
                        [condition] if condition.raw_args.is_empty()
                            && condition.kind == ParsedConditionKind::None(NoneMode::SkillActionAfterHit)
                    )
            }))
        .then_some(request)
    }

    pub(crate) fn logic_request(&self, skill_id: i32) -> &TargetRequest {
        static DEFAULT: TargetRequest = TargetRequest {
            code: 0,
            raw: Vec::new(),
        };
        let effect_id = self.aliases.get(&skill_id).copied().unwrap_or(skill_id);
        self.logic_targets.get(&effect_id).unwrap_or(&DEFAULT)
    }

    pub fn damage_rate(&self, skill_id: i32) -> i32 {
        let effect_id = self.aliases.get(&skill_id).copied().unwrap_or(skill_id);
        self.damage_rates
            .get(&effect_id)
            .copied()
            .unwrap_or_default()
    }

    pub fn is_passive(&self, skill_id: i32) -> bool {
        let effect_id = self.aliases.get(&skill_id).copied().unwrap_or(skill_id);
        self.skill_types
            .get(&effect_id)
            .is_some_and(|skill_type| *skill_type != 0)
    }

    pub fn is_active(&self, skill_id: i32) -> bool {
        let effect_id = self.aliases.get(&skill_id).copied().unwrap_or(skill_id);
        self.skill_types.get(&effect_id) == Some(&0)
    }

    pub fn skill_type(&self, skill_id: i32) -> i32 {
        let effect_id = self.aliases.get(&skill_id).copied().unwrap_or(skill_id);
        self.skill_effect_types
            .get(&effect_id)
            .copied()
            .unwrap_or_default()
    }

    pub fn extra_kind(&self, skill_id: i32) -> i32 {
        let effect_id = self.aliases.get(&skill_id).copied().unwrap_or(skill_id);
        self.extra_kinds
            .get(&effect_id)
            .copied()
            .unwrap_or_default()
    }

    pub fn big_skill_point(&self, skill_id: i32) -> i32 {
        let effect_id = self.aliases.get(&skill_id).copied().unwrap_or(skill_id);
        self.big_skill_points
            .get(&effect_id)
            .copied()
            .unwrap_or_default()
    }

    pub fn is_big_skill(&self, skill_id: i32) -> bool {
        let effect_id = self.aliases.get(&skill_id).copied().unwrap_or(skill_id);
        self.big_skills.get(&effect_id).copied().unwrap_or_default()
    }

    pub fn target_limit(&self, skill_id: i32) -> usize {
        let effect_id = self.aliases.get(&skill_id).copied().unwrap_or(skill_id);
        self.target_limits
            .get(&effect_id)
            .copied()
            .unwrap_or_default()
            .max(0) as usize
    }

    pub fn condition_kind(
        &self,
        skill_id: i32,
        key: crate::engine::skill::rule::DefinitionKey,
    ) -> Option<&ParsedConditionKind> {
        self.get(skill_id)?
            .slots
            .iter()
            .find_map(|slot| {
                query::find(&slot.conditions, &|condition| {
                    key.matches(condition.opcode, &condition.type_name)
                })
            })
            .map(|condition| &condition.kind)
    }

    pub fn round_limit_for_condition(
        &self,
        skill_id: i32,
        key: crate::engine::skill::rule::DefinitionKey,
    ) -> i32 {
        self.get(skill_id)
            .and_then(|effect| {
                effect
                    .slots
                    .iter()
                    .find(|slot| {
                        query::find(&slot.conditions, &|condition| {
                            key.matches(condition.opcode, &condition.type_name)
                        })
                        .is_some()
                    })
                    .map(|slot| slot.round_limit)
            })
            .unwrap_or_default()
    }

    pub fn limit_for_condition(
        &self,
        skill_id: i32,
        key: crate::engine::skill::rule::DefinitionKey,
    ) -> i32 {
        self.get(skill_id)
            .and_then(|effect| {
                effect
                    .slots
                    .iter()
                    .find(|slot| {
                        query::find(&slot.conditions, &|condition| {
                            key.matches(condition.opcode, &condition.type_name)
                        })
                        .is_some()
                    })
                    .map(|slot| slot.limit)
            })
            .unwrap_or_default()
    }

    pub fn subscriptions(&self, skill_id: i32) -> Vec<SubscriptionKey> {
        let Some(effect) = self.get(skill_id) else {
            return Vec::new();
        };
        let mut subscriptions = Vec::new();
        for slot in &effect.slots {
            if !crate::engine::skill::behavior::is_slot_supported(slot) {
                continue;
            }
            for subscription in slot.subscriptions() {
                if !subscriptions.contains(&subscription) {
                    subscriptions.push(subscription);
                }
            }
        }
        subscriptions
    }

    pub fn compiled_subscriptions(
        &self,
        skill_id: i32,
    ) -> Result<Vec<SubscriptionKey>, crate::engine::skill::rule::route::RouteError> {
        let Some(effect) = self.get(skill_id) else {
            return Ok(Vec::new());
        };
        let mut subscriptions = Vec::new();
        for slot in &effect.slots {
            if !crate::engine::skill::behavior::is_slot_supported(slot) {
                continue;
            }
            for subscription in slot.compiled_subscriptions()? {
                if !subscriptions.contains(&subscription) {
                    subscriptions.push(subscription);
                }
            }
        }
        Ok(subscriptions)
    }

    pub fn compiled_subscription_lanes(&self, skill_id: i32) -> SubscriptionLanes {
        let Some(entry) = self.entry(skill_id) else {
            return Ok(Vec::new());
        };
        entry
            .subscriptions
            .clone()
            .unwrap_or_else(|| Self::compile_subscription_lanes(&entry.parsed))
    }

    fn compile_subscription_lanes(effect: &ParsedSkillEffect) -> SubscriptionLanes {
        let mut lanes = Vec::new();
        for (slot_index, slot) in effect.slots.iter().enumerate() {
            if !crate::engine::skill::behavior::is_slot_supported(slot) {
                continue;
            }
            for subscription in slot.compiled_subscriptions()? {
                if !lanes
                    .iter()
                    .any(|(known_slot, known): &(usize, SubscriptionKey)| {
                        *known_slot == slot_index
                            && known.event == subscription.event
                            && known.phase == subscription.phase
                    })
                {
                    lanes.push((slot_index, subscription));
                }
            }
        }
        Ok(lanes)
    }

    pub(crate) fn completion_lanes(
        &self,
        skill_id: i32,
    ) -> Result<Vec<(usize, SubscriptionKey)>, crate::engine::skill::rule::route::RouteError> {
        let mut lanes = Vec::new();
        if let Some(effect) = self.get(skill_id) {
            for (index, slot) in effect.slots.iter().enumerate() {
                if crate::engine::skill::behavior::is_slot_supported(slot)
                    && let Some(key) = slot.completion()?
                {
                    lanes.push((index, key));
                }
            }
        }
        Ok(lanes)
    }

    pub fn issues(&self, skill_id: i32) -> &[RuleIssue] {
        let effect_id = self.aliases.get(&skill_id).copied().unwrap_or(skill_id);
        self.issues
            .get(&effect_id)
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }
}

fn alternative_life_less_threshold(slot: &SkillEffectSlot) -> Option<i32> {
    let [condition] = slot.conditions.as_slice() else {
        return None;
    };
    if !crate::engine::skill::condition::registry::find_key(condition.opcode, &condition.type_name)
        .is_some_and(|definition| definition.shares_limit_with_equal_threshold)
    {
        return None;
    }
    match condition.kind {
        ParsedConditionKind::HpPermille {
            compare: crate::engine::skill::condition::ConditionCompare::LessThan,
            threshold,
        } => Some(threshold),
        _ => None,
    }
}

mod build;
mod parse;

pub use parse::{
    configured_big_skill_point, configured_extra_kind, configured_is_attack,
    configured_is_big_skill, global,
};
#[cfg(test)]
use parse::{parse_i32_list, parse_target};

#[cfg(test)]
mod tests;
