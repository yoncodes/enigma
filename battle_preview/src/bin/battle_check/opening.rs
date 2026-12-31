use std::io;

use anyhow::{Context, Result};
use battle::{catalog::BattleCatalog, tooling::replay::ReplayBattle};
use sonettobuf::{CardInfo, FightGroup};

pub(crate) fn print(db: &'static config::GameDB, episode_id: i32) -> Result<()> {
    std::thread::Builder::new()
        .name("battle-check-opening".to_owned())
        .stack_size(32 * 1024 * 1024)
        .spawn(move || run(db, episode_id))?
        .join()
        .map_err(|_| io::Error::other("opening simulation thread panicked"))?
}

fn run(db: &'static config::GameDB, episode_id: i32) -> Result<()> {
    let episode = db
        .episode
        .get(episode_id)
        .with_context(|| format!("episode {episode_id} is missing"))?;
    let configured = battle::tooling::configured_opening_cards(db, episode_id);
    let built = battle::dungeon::build_fight(
        BattleCatalog::new(db),
        &battle::dungeon::BattleRoster::default(),
        episode_id,
        episode.battle_id,
        &FightGroup::default(),
        battle::dungeon::FightOptions::default(),
        None,
    )?;
    let mut runtime = ReplayBattle::new(BattleCatalog::new(db), built.fight, Default::default())
        .map_err(anyhow::Error::msg)?;
    let round = runtime.start_round(None).map_err(anyhow::Error::msg)?;
    let push = runtime.card_info_push();

    match configured {
        Some(opening_cards) => {
            println!("opening.mode=configured");
            println!("opening.config={opening_cards}");
        }
        None => {
            println!("opening.mode=random-sample seed={}", episode.battle_id);
            println!("opening.config=<none>");
        }
    }
    print_cards("opening.raw", &round.team_a_cards1);
    print_cards("opening.deal", &push.deal_card_group);
    print_cards("opening.visible", &push.card_group);
    Ok(())
}

fn print_cards(label: &str, cards: &[CardInfo]) {
    let cards = cards
        .iter()
        .enumerate()
        .map(|(index, card)| {
            format!(
                "{}:{}#{} uid={}",
                index + 1,
                card.hero_id.unwrap_or_default(),
                card.skill_id.unwrap_or_default(),
                card.uid.unwrap_or_default()
            )
        })
        .collect::<Vec<_>>()
        .join(" | ");
    println!("{label}={cards}");
}
