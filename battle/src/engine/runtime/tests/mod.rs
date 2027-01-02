use super::*;
use crate::engine::manager::card::CardSetup;
use sonettobuf::{
    BeginRoundOper, BeginRoundRequest, FightEntityInfo, FightTeam, UseClothSkillRequest,
};

mod absorb_layout;
mod assist_payment;
mod auto_battle;
mod cards;
mod cloth;
mod core;
mod intervals;
mod qte;
mod rounds;
mod spellbox_stock;
mod terminal;

fn runtime(mut fight: Fight) -> BattleRuntime {
    fight.version.get_or_insert(FightVersion::V6.as_i32());
    BattleRuntime::new(
        crate::catalog::BattleCatalog::new(crate::test_support::game_data()),
        fight,
        Default::default(),
    )
    .unwrap()
}
