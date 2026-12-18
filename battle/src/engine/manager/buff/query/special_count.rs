use super::*;

impl BuffManager {
    pub fn special_count_outputs(&self, hp: &HpManager) -> Vec<SpecialCountOutput> {
        let mut outputs = Vec::new();
        for marker in self.buffs.iter().filter(|active| active.effective) {
            let Some(state) = marker.special_count_state() else {
                continue;
            };
            let count = state.value;
            if marker.owner_uid == 0 || count <= 0 {
                continue;
            }
            let Some(channel) = marker
                .definition
                .as_ref()
                .and_then(|definition| {
                    definition
                        .features()
                        .iter()
                        .find(|feature| {
                            feature.values.first().is_some_and(|act_id| {
                                crate::engine::skill::buff_act::registry::kind(
                                    *act_id,
                                    &feature.act_type,
                                ) == Some(
                                    crate::engine::skill::buff_act::registry::BuffActKind::SpecialCountContinueChannelBuff,
                                )
                            })
                        })
                })
                .map(|feature| feature.values.as_slice())
            else {
                continue;
            };
            let [_, target_lane, output_buff_id, _] = channel else {
                continue;
            };
            let Some(output_definition) =
                BuffDefinition::configured(self.catalog().game_data(), *output_buff_id)
            else {
                continue;
            };
            let Some(output) = output_definition
                .features()
                .iter()
                .find(|feature| {
                    feature.values.first().is_some_and(|act_id| {
                        crate::engine::skill::buff_act::registry::kind(
                            *act_id,
                            &feature.act_type,
                        ) == Some(
                            crate::engine::skill::buff_act::registry::BuffActKind::AddAttrBySpecialCount,
                        )
                    })
                })
            else {
                continue;
            };
            let [output_act_id, _, base, per_count, marker_ids @ ..] = output.values.as_slice()
            else {
                continue;
            };
            let amount = *base + *per_count * self.special_count(marker.owner_uid, marker_ids);
            let team_type = marker.team_type;
            for target in self.entities.iter().filter(|target| {
                hp.current(target.uid) > 0
                    && match target_lane {
                        1 => target.team_type == team_type,
                        2 => target.team_type != team_type,
                        103 | 309 => target.uid == marker.owner_uid,
                        _ => false,
                    }
            }) {
                if self.buffs.iter().any(|active| {
                    active.effective
                        && active.owner_uid == target.uid
                        && active.buff.buff_id == Some(*output_buff_id)
                        && active.buff.from_uid == Some(marker.owner_uid)
                }) {
                    continue;
                }
                outputs.push(SpecialCountOutput {
                    source_uid: marker.owner_uid,
                    marker_buff_id: marker.buff.buff_id.unwrap_or_default(),
                    target_uid: target.uid,
                    output_buff_id: *output_buff_id,
                    output_act_id: *output_act_id,
                    amount,
                });
            }
        }
        outputs
    }

    pub fn special_count(&self, owner_uid: i64, marker_ids: &[i32]) -> i32 {
        self.buffs
            .iter()
            .filter(|active| active.effective)
            .filter(|active| {
                active.owner_uid == owner_uid
                    && marker_ids
                        .iter()
                        .any(|id| *id == active.type_id || active.buff.buff_id == Some(*id))
            })
            .filter_map(|active| active.special_count_state().map(|state| state.value))
            .sum()
    }
}
