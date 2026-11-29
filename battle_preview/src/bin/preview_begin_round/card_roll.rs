use anyhow::{Context, ensure};
use battle::tooling::replay::{ObservedCardPick, ObservedQueuedCard, same_play};
use sonettobuf::{
    AutoRoundReply, BeginRoundRequest, FightRound, effect_type_enum::EffectType,
    fight_step::ActType,
};

#[derive(Clone, Copy)]
pub(super) struct CardRoll {
    pub round: i32,
    pub pick: usize,
}

impl CardRoll {
    pub(super) fn from_args(args: &mut Vec<String>) -> anyhow::Result<Option<Self>> {
        const FLAG: &str = "--auto-card-roll";
        let Some(index) = args.iter().position(|arg| arg == FLAG) else {
            return Ok(None);
        };
        args.remove(index);
        ensure!(
            !args.iter().any(|arg| arg == FLAG),
            "{FLAG} can only be provided once"
        );
        let (round, pick) = args
            .get(index)
            .and_then(|arg| arg.split_once(':'))
            .context("--auto-card-roll needs ROUND:PICK (both one-based)")?;
        let round = round.parse::<i32>()?;
        let pick = pick.parse::<usize>()?;
        ensure!(round > 0 && pick > 0, "round and pick must be positive");
        args.remove(index);
        Ok(Some(Self { round, pick }))
    }

    pub(super) fn observe(
        self,
        auto: &AutoRoundReply,
        submitted: &BeginRoundRequest,
        round: &FightRound,
    ) -> anyhow::Result<ObservedCardPick> {
        ensure!(
            auto.devices_opers.is_empty() && submitted.devices_opers.is_empty(),
            "card roll requires an ordinary card queue"
        );
        ensure!(
            auto.cloth_skill
                .as_ref()
                .is_none_or(|skill| skill.skill_id.unwrap_or_default() == 0),
            "card roll requires a plan without a cloth request"
        );
        let prefix = auto
            .opers
            .get(..self.pick)
            .context("observed pick is outside the plan")?;
        let submitted = submitted
            .opers
            .get(..self.pick)
            .context("observed pick was never submitted")?;
        ensure!(
            prefix.iter().zip(submitted).all(|(a, b)| same_play(a, b)),
            "observed prefix does not match the submitted cards"
        );
        let operation = &prefix[self.pick - 1];
        ensure!(
            operation.param3.unwrap_or_default() == 0
                && operation
                    .card_param1
                    .as_deref()
                    .unwrap_or_default()
                    .is_empty(),
            "observed pick uses a separate card choice"
        );
        let position = i32::try_from(self.pick)?;
        let hand_index = operation
            .param1
            .and_then(|index| usize::try_from(index).ok())
            .and_then(|index| index.checked_sub(1))
            .context("observed pick has no valid hand index")?;
        let target_uid = operation.to_id.context("observed pick has no target")?;
        let mut queues = round
            .fight_step
            .iter()
            .flat_map(|step| &step.act_effect)
            .filter(|effect| effect.effect_type == Some(EffectType::Usecards as i32));
        let queue = queues
            .next()
            .context("observed round has no submitted card list")?;
        ensure!(
            queues.next().is_none(),
            "observed round has multiple submitted card lists"
        );
        let cards = queue
            .card_info_list
            .get(..self.pick)
            .context("submitted card list does not include the observed pick")?;
        let card = &cards[self.pick - 1];
        let source_uid = card.uid.context("submitted card has no source")?;
        let skill_id = card.skill_id.context("submitted card has no skill")?;
        let mut frames = round.fight_step.iter().filter(|step| {
            step.act_type == Some(ActType::Skill as i32)
                && step.card_index == Some(position)
                && step.from_id == Some(source_uid)
        });
        let frame = frames
            .next()
            .context("observed pick has no executed skill frame")?;
        ensure!(
            frames.next().is_none()
                && frame.to_id == Some(target_uid)
                && frame.act_id == Some(skill_id),
            "observed pick does not resolve to one matching skill frame"
        );
        Ok(ObservedCardPick {
            prefix: prefix[..self.pick - 1]
                .iter()
                .zip(cards)
                .map(|(operation, card)| {
                    Ok(ObservedQueuedCard {
                        operation: operation.clone(),
                        source_uid: card.uid.context("earlier submitted card has no source")?,
                        skill_id: card
                            .skill_id
                            .context("earlier submitted card has no skill")?,
                    })
                })
                .collect::<anyhow::Result<_>>()?,
            hand_index,
            source_uid,
            skill_id,
            target_uid,
        })
    }
}
