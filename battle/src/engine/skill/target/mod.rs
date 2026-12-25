pub(crate) mod card_selection;
pub mod pool;
pub mod request;
pub mod resolve;

pub(crate) use card_selection::CardSelectionResolver;
pub use pool::{EntityDamageType, TargetContext, TargetEntity, TargetPool};
pub use request::TargetRequest;
pub(crate) use resolve::prefers_random_ai_target;
pub use resolve::{
    TargetResolver, is_mapped_target_code, is_supported_target, targets_enemy, uses_explicit_target,
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BehaviorTargetOrder {
    #[default]
    Resolved,
    EntityIdentityMap,
}
