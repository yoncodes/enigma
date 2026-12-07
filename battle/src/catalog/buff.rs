use super::*;

impl BattleCatalog {
    pub(crate) fn lingering_glow_attribute_buff(self) -> Option<LingeringGlowAttributeBuff> {
        self.lingering_glow_attribute_buff
    }

    pub(crate) fn impromptu_definition(self) -> Option<ImpromptuDefinition> {
        self.impromptu_definition
    }

    pub(crate) fn magic_circle(self, circle_id: i32) -> Option<MagicCircleDefinition> {
        magic_circle_definition(self.game_data, circle_id)
    }

    pub(crate) fn magic_circle_thresholds(self) -> Vec<FieldThreshold> {
        self.game_data
            .fight_dnsz
            .iter()
            .filter_map(|threshold| {
                let circle = self.game_data.magic_circle.get(threshold.id)?;
                Some(FieldThreshold {
                    level: threshold.level,
                    progress: threshold.progress,
                    definition: FieldDefinition {
                        field_id: threshold.id,
                        duration: circle.round,
                    },
                })
            })
            .collect()
    }

    pub(crate) fn is_initial_electric_field(self, circle_id: i32, level: i32) -> bool {
        self.game_data
            .fight_dnsz
            .iter()
            .any(|field| field.id == circle_id && field.level == level && field.progress == 0)
    }

    pub(crate) fn is_electric_field(self, circle_id: i32) -> bool {
        self.game_data.fight_dnsz.get(circle_id).is_some()
    }

    pub(crate) fn is_terminal_electric_field(self, circle_id: i32) -> bool {
        let fields = &self.game_data.fight_dnsz;
        fields.get(circle_id).is_some_and(|field| {
            fields
                .iter()
                .all(|candidate| candidate.level <= field.level)
        })
    }

    pub(crate) fn uses_array_duration(self, circle_id: i32) -> bool {
        !self.is_electric_field(circle_id)
            && self.game_data.magic_wqsz.get(circle_id).is_none()
            && self
                .game_data
                .magic_circle
                .get(circle_id)
                .is_some_and(|row| row.round > 0)
    }

    pub(crate) fn next_magic_circle_level(self, circle_id: i32) -> Option<MagicCircleLevel> {
        let current = self.game_data.magic_wqsz.get(circle_id)?;
        let next = self
            .game_data
            .magic_wqsz
            .iter()
            .find(|row| row.group == current.group && row.level == current.level + 1)?;
        let circle = self.magic_circle(next.id)?;
        Some(MagicCircleLevel {
            definition: FieldDefinition {
                field_id: next.id,
                duration: circle.duration,
            },
            level: next.level,
            linked_buffs: circle.linked_buffs,
        })
    }

    pub(crate) fn return_magic_circle_level(self, circle_id: i32) -> Option<MagicCircleLevel> {
        let current = self.game_data.magic_wqsz.get(circle_id)?;
        let returned = self
            .game_data
            .magic_wqsz
            .iter()
            .find(|row| row.group == current.group && row.level == current.return_level)?;
        let circle = self.magic_circle(returned.id)?;
        Some(MagicCircleLevel {
            definition: FieldDefinition {
                field_id: returned.id,
                duration: circle.duration,
            },
            level: returned.level,
            linked_buffs: circle.linked_buffs,
        })
    }

    pub(crate) fn buff_has_effect_count(self, buff_id: i32) -> bool {
        self.game_data
            .skill_buff
            .get(buff_id)
            .is_some_and(|buff| buff.effect_count > 0)
    }

    pub(crate) fn buff_expires_after_owner_attack(self, buff_id: i32) -> bool {
        self.game_data
            .skill_buff
            .get(buff_id)
            .is_some_and(|buff| Self::owner_attack_expiry(self.game_data, buff))
    }

    pub(crate) fn owner_attack_expiry(
        game: &config::GameDB,
        buff: &config::skill_buff::SkillBuff,
    ) -> bool {
        let type_id = if buff.type_id == 0 {
            buff.id
        } else {
            buff.type_id
        };
        game.skill_bufftype
            .get(type_id)
            .is_some_and(|buff_type| buff_type.take_act == "1")
    }

    pub(crate) fn buff_features(self, buff_id: i32) -> Vec<ConfiguredBuffFeature> {
        self.game_data
            .skill_buff
            .get(buff_id)
            .into_iter()
            .flat_map(|buff| buff.features.split('|'))
            .filter_map(|raw| {
                let values = raw
                    .split('#')
                    .map(str::parse)
                    .collect::<Result<Vec<i32>, _>>()
                    .ok()?;
                let act = self.game_data.buff_act.get(*values.first()?)?;
                Some(ConfiguredBuffFeature {
                    act_type: act.r#type.clone(),
                    effect_time: act.effect_time,
                    effect_condition: act.effect_condition,
                    raw: raw.to_owned(),
                    values,
                })
            })
            .collect()
    }

    pub(crate) fn buff_feature_tokens(self, buff_id: i32) -> Vec<String> {
        self.game_data
            .skill_buff
            .get(buff_id)
            .map(|row| row.features.as_str())
            .unwrap_or_default()
            .split('|')
            .map(str::trim)
            .filter(|token| !token.is_empty())
            .map(str::to_owned)
            .collect()
    }

    pub(crate) fn buff_feature_rows(self, buff_id: i32) -> Vec<&'static str> {
        self.game_data
            .skill_buff
            .get(buff_id)
            .into_iter()
            .flat_map(|buff| buff.features.split('|'))
            .collect()
    }

    pub(crate) fn buff_type_id(self, buff_id: i32) -> i32 {
        self.game_data
            .skill_buff
            .get(buff_id)
            .map(|row| row.type_id)
            .unwrap_or_default()
    }

    pub(crate) fn burn_buff_type_id(self) -> Option<i32> {
        self.game_data
            .fight_const
            .get(BURN_BUFF_FIGHT_CONST)?
            .value
            .parse()
            .ok()
    }

    pub(crate) fn buff_status(
        self,
        buff_id: i32,
    ) -> Option<crate::engine::manager::buff::BuffStatus> {
        let buff = self.game_data.skill_buff.get(buff_id)?;
        let type_id = if buff.type_id == 0 {
            buff.id
        } else {
            buff.type_id
        };
        let status_id = self
            .game_data
            .skill_bufftype
            .get(type_id)
            .map(|buff_type| buff_type.r#type)
            .unwrap_or(buff.is_good_buff);
        Some(crate::engine::manager::buff::BuffStatus::from_id(status_id))
    }

    pub(crate) fn buff_act_definition(
        self,
        opcode: i32,
    ) -> Option<&'static crate::engine::skill::buff_act::registry::BuffActDefinition> {
        let act = self.game_data.buff_act.get(opcode)?;
        crate::engine::skill::buff_act::registry::find(opcode, &act.r#type)
    }

    pub(crate) fn buff_act_name(self, opcode: i32) -> Option<&'static str> {
        self.game_data
            .buff_act
            .get(opcode)
            .map(|act| act.r#type.as_str())
    }

    pub(crate) fn buff_act_origin(
        self,
        opcode: i32,
        expected_kind: crate::engine::skill::buff_act::registry::BuffActKind,
    ) -> Option<CommandOrigin> {
        let definition = self.buff_act_definition(opcode)?;
        (definition.kind == expected_kind).then_some(CommandOrigin {
            domain: RuleDomain::BuffAct,
            key: definition.key,
        })
    }
}
