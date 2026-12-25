#[cfg(test)]
pub(super) use queue::{reaction_counterparty, reaction_skill_target};

use super::*;
use crate::engine::{
    manager::{
        buff::{BuffCommand, BuffEntryHaloFanout},
        card::{CardCommand, CardSetUltimateAvailability},
    },
    skill::rule::{CommandOrigin, DefinitionKey, RuleDomain, output::BattleCommand},
};

mod dispatch;
mod event;
mod queue;

pub(super) use dispatch::terminal_owner_scope;
pub(super) use dispatch::{ReactionDispatch, dispatch_owner_reactions, dispatch_reactions};
#[cfg(test)]
pub(super) use event::dispatch_event_batch;
pub(super) use event::ordered_hit_entities;
pub(super) use event::queue_be_attacked_consumption;
pub(super) use event::queued_buff_act_feature_op;
pub(super) use event::{EventFrame, ReactionAccess, ReactionSelection, dispatch_event_groups};
pub(super) use queue::{ReactionFrame, queued_reactions};
