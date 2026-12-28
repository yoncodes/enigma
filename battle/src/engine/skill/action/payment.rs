use crate::engine::manager::{
    eureka::EurekaCommand,
    ex_point::{ExPointChange, ExPointCommand},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActionPayment {
    ExPoint {
        cost: ExPointCommand,
        composition: Vec<ExPointChange>,
    },
    AssistPower(EurekaCommand),
}

impl ActionPayment {
    pub fn moxie_spent(&self) -> Option<i32> {
        match self {
            Self::ExPoint { cost, .. } => Some(match cost {
                ExPointCommand::Spend(change) => change.delta.saturating_neg().max(0),
                _ => 0,
            }),
            Self::AssistPower(_) => None,
        }
    }
}
