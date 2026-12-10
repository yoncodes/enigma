use super::{CardInfo, HashSet, RoundDeterminism, SkillRequest};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandEnchantChoice {
    pub action: SkillRequest,
    pub cards: Vec<HandEnchantCard>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandEnchantCard {
    pub index: usize,
    pub uid: i64,
    pub skill_id: i32,
}

impl RoundDeterminism {
    pub fn enqueue_hand_enchants(&mut self, choices: impl IntoIterator<Item = HandEnchantChoice>) {
        self.hand_enchant_choices.extend(choices);
    }

    pub(crate) fn take_hand_enchant(
        &mut self,
        action: SkillRequest,
        hand: &[CardInfo],
        candidates: &[usize],
        count: usize,
    ) -> Option<Vec<usize>> {
        let index = self
            .hand_enchant_choices
            .iter()
            .position(|choice| choice.action == action)?;
        let choice = self.hand_enchant_choices.remove(index);
        let mut seen = HashSet::new();
        if choice.cards.len() != count.min(candidates.len())
            || !choice.cards.iter().all(|pick| {
                seen.insert(pick.index)
                    && candidates.contains(&pick.index)
                    && hand.get(pick.index).is_some_and(|card| {
                        card.uid == Some(pick.uid) && card.skill_id == Some(pick.skill_id)
                    })
            })
        {
            return None;
        }
        Some(choice.cards.into_iter().map(|pick| pick.index).collect())
    }
}
