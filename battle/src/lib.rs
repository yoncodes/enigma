pub mod catalog;
pub mod dungeon;
pub mod hero;
pub mod tooling;
pub mod tower;

mod battle;
mod engine;

pub use battle::Battle;
pub use engine::runtime::{AutoRoundError, AutoRoundPlanner, BattleOutcome};

#[cfg(test)]
pub(crate) mod test_support;
