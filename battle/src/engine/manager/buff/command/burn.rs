use super::{BuffReplaceResult, GrantAction, GrantPlan};
use crate::engine::skill::buff_act::registry::BuffActKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BurnApplication {
    pub source_uid: i64,
    pub target_uid: i64,
    pub buff_id: i32,
    pub layers: i32,
    pub partial_overflow: i32,
}

impl BurnApplication {
    pub(super) fn with_committed_add_layer(mut self, change: &BuffReplaceResult) -> Self {
        if let Some(added) = change.added.as_ref().filter(|added| {
            added.target_uid == self.target_uid && added.buff.buff_id == Some(self.buff_id)
        }) {
            self.layers = added.buff.layer.unwrap_or(self.layers);
        }
        self
    }

    pub(super) fn with_partial_overflow(mut self, change: &BuffReplaceResult) -> Self {
        if let Some(stored) = change
            .refreshed
            .iter()
            .find(|update| {
                update.target_uid == self.target_uid && update.after.buff_id == Some(self.buff_id)
            })
            .map(|update| {
                update.after.layer.unwrap_or_default() - update.before.layer.unwrap_or_default()
            })
        {
            self.partial_overflow = (self.layers - stored).max(0);
        }
        self
    }
}

impl GrantPlan {
    pub(super) fn burn_application(&self) -> Option<BurnApplication> {
        if self.transition.is_some()
            || !matches!(self.action, GrantAction::Add | GrantAction::RefreshLayer)
            || !self.definition.uses_stack_layer()
            || !self.definition.features().iter().any(|feature| {
                feature.arguments_supported && feature.kind == Some(BuffActKind::Burn)
            })
        {
            return None;
        }
        let layers =
            self.definition
                .raw_layer(self.args.layer, self.args.layer_specified, self.args.count);
        (layers > 0).then_some(BurnApplication {
            source_uid: self.route.source_uid,
            target_uid: self.route.target_uid,
            buff_id: self.route.buff_id,
            layers,
            partial_overflow: 0,
        })
    }
}
