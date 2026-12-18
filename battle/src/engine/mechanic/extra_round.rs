use crate::engine::{
    manager::{
        BattleManagers,
        buff::{BuffActInfoMarkerResult, BuffChanges, BuffCommand, BuffSetState},
    },
    skill::{
        action::SkillRequest,
        buff_act::{self, registry::BuffActKind},
        rule::DefinitionKey,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExtraRoundGrant {
    pub skill: SkillRequest,
    pub carrier_buff_id: i32,
    pub carrier_buff_uid: i64,
    pub act_key: DefinitionKey,
}

impl ExtraRoundGrant {
    #[cfg(test)]
    pub fn for_skill(skill: SkillRequest) -> Self {
        Self {
            skill,
            carrier_buff_id: 0,
            carrier_buff_uid: 0,
            act_key: DefinitionKey::new(0, ""),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExtraRoundGranted {
    pub grant: ExtraRoundGrant,
    pub team_type: i32,
    pub buff: BuffChanges,
    pub marker: BuffActInfoMarkerResult,
    pub cards: Vec<sonettobuf::CardInfo>,
    pub deck_count: i32,
}

pub fn grant(managers: &mut BattleManagers, owner_uid: i64) -> Option<ExtraRoundGranted> {
    let feature = managers
        .buff
        .active_features(&managers.hp)
        .into_iter()
        .find(|feature| {
            feature.owner_uid == owner_uid
                && buff_act::is_kind(feature, BuffActKind::BuffOwnedCharge)
        })?;
    let [trigger, limit, linked_skill] = feature.values.get(1..)? else {
        return None;
    };
    let origin = buff_act::feature_command_origin(&feature)?;
    let act_id = feature.act_id()?;
    let mut snapshot = managers.buff.snapshot(owner_uid, feature.buff_uid)?;
    let info = snapshot
        .act_info
        .iter_mut()
        .find(|info| info.act_id == Some(act_id))?;
    let [current] = info.param.as_slice() else {
        return None;
    };
    if info.str_param.as_deref() != Some("") || *current < *trigger || *current > *limit {
        return None;
    }
    let next = current - trigger;
    info.param = vec![next];
    let buff = managers
        .execute_buff(BuffCommand::SetInternalState(BuffSetState {
            origin,
            target_uid: owner_uid,
            buff_uid: feature.buff_uid,
            ex_info: None,
            params: None,
            act_info: Some(snapshot.act_info),
        }))
        .ok()?;
    Some(ExtraRoundGranted {
        grant: ExtraRoundGrant {
            skill: SkillRequest {
                source_uid: owner_uid,
                skill_id: *linked_skill,
            },
            carrier_buff_id: feature.buff_id,
            carrier_buff_uid: feature.buff_uid,
            act_key: origin.key,
        },
        team_type: feature.team_type,
        buff,
        marker: BuffActInfoMarkerResult {
            target_uid: owner_uid,
            buff_uid: feature.buff_uid,
            act_id,
            params: vec![next],
            str_param: Some(String::new()),
            team_type: 0,
        },
        cards: managers.card.hand().to_vec(),
        deck_count: managers.card.deck_num(),
    })
}
