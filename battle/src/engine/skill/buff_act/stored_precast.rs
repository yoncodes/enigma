use super::{
    BuffActRuleOp, command_origin,
    registry::{BuffActKind, RuntimeContext},
};
use crate::engine::{
    event::{kind::EventKind, payload::BattleEvent},
    fight::rules::Side,
    manager::{
        BattleManagers,
        card::{CardCommand, EnchantedType},
    },
    skill::rule::{
        CommandOrigin,
        output::{BattleCommand, RuleOp},
    },
};

pub(crate) fn is_storage(id: Option<i32>, name: &str, _: i32) -> bool {
    id.and_then(|id| super::registry::kind(id, name)) == Some(BuffActKind::StoreClearTempCard)
}

pub(crate) struct StorageRule {
    pub capacity: usize,
    pub delay: i32,
    pub enchant: EnchantedType,
    pub duration: i32,
    pub per_round: usize,
    pub moxie: i32,
}

impl StorageRule {
    pub(crate) fn parse(args: &[i32]) -> Option<Self> {
        let &[capacity, delay, enchant, duration, per_round, moxie] = args else {
            return None;
        };
        if capacity <= 0 || delay <= 0 || duration <= 0 || per_round <= 0 || moxie <= 0 {
            return None;
        }
        Some(Self {
            capacity: capacity as usize,
            delay,
            enchant: EnchantedType::try_from(enchant).ok()?,
            duration,
            per_round: per_round as usize,
            moxie,
        })
    }
}

pub(super) fn round_start(context: &mut RuntimeContext<'_>) -> Option<Vec<BuffActRuleOp>> {
    let sub = context.subscriber;
    if !matches!(
        context.event,
        Some(BattleEvent::Kind(EventKind::RoundStartCard))
    ) {
        return None;
    }
    if !sub.owner_alive
        || !Side::Attacker.is(sub.team_type)
        || !context.managers.entity.is_main_combatant(sub.owner_uid)
        || !context
            .managers
            .card
            .has_stored_precasts(sub.owner_uid, sub.buff_uid)
    {
        return Some(Vec::new());
    }
    let command = CardCommand::ReleaseStoredPrecasts {
        origin: command_origin(sub)?,
        owner_uid: sub.owner_uid,
        buff_uid: sub.buff_uid,
        immediate: false,
    };
    Some(vec![BuffActRuleOp::instance(RuleOp::Command(
        BattleCommand::Card(command),
    ))])
}

pub(crate) fn release_now(
    managers: &BattleManagers,
    owner_uid: i64,
    origin: CommandOrigin,
) -> Vec<RuleOp> {
    managers
        .buff
        .active_features_where(&managers.hp, is_storage)
        .into_iter()
        .filter(|feature| {
            feature.owner_uid == owner_uid
                && feature.owner_alive
                && Side::Attacker.is(feature.team_type)
                && managers.entity.is_main_combatant(owner_uid)
                && managers
                    .card
                    .has_stored_precasts(owner_uid, feature.buff_uid)
        })
        .map(|feature| {
            RuleOp::Command(BattleCommand::Card(CardCommand::ReleaseStoredPrecasts {
                origin,
                owner_uid,
                buff_uid: feature.buff_uid,
                immediate: true,
            }))
        })
        .collect()
}
