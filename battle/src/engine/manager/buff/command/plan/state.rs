use super::*;

impl BuffManager {
    pub(super) fn plan_accrue_attack_attribute(
        &self,
        update: BuffAccrueAttackAttribute,
    ) -> Result<AccumulateCappedActStatePlan, BuffCommandError> {
        if update.target_uid == 0
            || update.buff_uid <= 0
            || update.act_id <= 0
            || update.step >= 0
            || update.minimum > update.step
        {
            return Err(BuffCommandError::InvalidSetState);
        }
        let buff = self
            .snapshot(update.target_uid, update.buff_uid)
            .ok_or(BuffCommandError::InvalidSetState)?;
        let mut act_info = buff.act_info;
        let mut matching = act_info
            .iter_mut()
            .filter(|info| info.act_id == Some(update.act_id));
        let info = matching.next().ok_or(BuffCommandError::InvalidSetState)?;
        if matching.next().is_some() || !info.param.is_empty() {
            return Err(BuffCommandError::InvalidSetState);
        }
        let current = info
            .str_param
            .as_deref()
            .and_then(|raw| raw.parse::<i32>().ok())
            .filter(|value| (update.minimum..=0).contains(value))
            .ok_or(BuffCommandError::InvalidSetState)?;
        let next = current.saturating_add(update.step).max(update.minimum);
        let str_param = Some(next.to_string());
        let marker = (next != current).then(|| BuffActInfoMarkerResult {
            target_uid: update.target_uid,
            buff_uid: update.buff_uid,
            act_id: update.act_id,
            params: Vec::new(),
            str_param: str_param.clone(),
            team_type: 0,
        });
        info.str_param = str_param;
        Ok(AccumulateCappedActStatePlan {
            state: SetStatePlan {
                target_uid: update.target_uid,
                buff_uid: update.buff_uid,
                ex_info: None,
                params: None,
                act_info: Some(act_info),
                exists: true,
            },
            marker,
        })
    }

    pub(super) fn plan_set_amount(
        &self,
        update: BuffSetAmount,
    ) -> Result<SetAmountPlan, BuffCommandError> {
        let value = match update.amount {
            BuffAmount::Layer(value) | BuffAmount::Count(value) => value,
        };
        if update.target_uid == 0 || update.buff_uid <= 0 || value < 0 {
            return Err(BuffCommandError::InvalidSetAmount);
        }
        let exists = self.buffs.iter().any(|active| {
            active.owner_uid == update.target_uid && active.buff.uid == Some(update.buff_uid)
        });
        Ok(SetAmountPlan {
            target_uid: update.target_uid,
            buff_uid: update.buff_uid,
            amount: update.amount,
            exists,
        })
    }

    pub(super) fn plan_set_state(
        &self,
        update: BuffSetState,
    ) -> Result<SetStatePlan, BuffCommandError> {
        if update.target_uid == 0
            || update.buff_uid <= 0
            || (update.ex_info.is_none() && update.params.is_none() && update.act_info.is_none())
        {
            return Err(BuffCommandError::InvalidSetState);
        }
        let exists = self.buffs.iter().any(|active| {
            active.owner_uid == update.target_uid && active.buff.uid == Some(update.buff_uid)
        });
        Ok(SetStatePlan {
            target_uid: update.target_uid,
            buff_uid: update.buff_uid,
            ex_info: update.ex_info,
            params: update.params,
            act_info: update.act_info,
            exists,
        })
    }

    pub(super) fn plan_accumulate_capped_act_state(
        &self,
        update: BuffAccumulateCappedActState,
    ) -> Result<AccumulateCappedActStatePlan, BuffCommandError> {
        if update.target_uid == 0
            || update.buff_uid <= 0
            || update.act_id <= 0
            || update.delta <= 0
            || update.maximum <= 0
        {
            return Err(BuffCommandError::InvalidSetState);
        }
        let buff = self
            .snapshot(update.target_uid, update.buff_uid)
            .ok_or(BuffCommandError::InvalidSetState)?;
        let mut act_info = buff.act_info;
        let mut matching = act_info
            .iter_mut()
            .filter(|info| info.act_id == Some(update.act_id));
        let info = matching.next().ok_or(BuffCommandError::InvalidSetState)?;
        if matching.next().is_some() || info.str_param.as_deref() != Some("") {
            return Err(BuffCommandError::InvalidSetState);
        }
        let [current] = info.param.as_slice() else {
            return Err(BuffCommandError::InvalidSetState);
        };
        if !(0..=update.maximum).contains(current) {
            return Err(BuffCommandError::InvalidSetState);
        }
        let next = current.saturating_add(update.delta).min(update.maximum);
        let marker = (next != *current).then(|| BuffActInfoMarkerResult {
            target_uid: update.target_uid,
            buff_uid: update.buff_uid,
            act_id: update.act_id,
            params: vec![next],
            str_param: Some(String::new()),
            team_type: 0,
        });
        info.param = vec![next];
        info.str_param = Some(String::new());
        Ok(AccumulateCappedActStatePlan {
            state: SetStatePlan {
                target_uid: update.target_uid,
                buff_uid: update.buff_uid,
                ex_info: None,
                params: None,
                act_info: Some(act_info),
                exists: true,
            },
            marker,
        })
    }
}
