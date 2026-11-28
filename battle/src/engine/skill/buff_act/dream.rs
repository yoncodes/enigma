use crate::engine::{
    manager::card::{CardCommand, CardConvertRefilled, pool::card_for_target},
    skill::{
        buff_act::registry::RuntimeContext,
        rule::output::{BattleCommand, RuleOp},
    },
};

pub(super) fn supports(args: &[i32]) -> bool {
    args == [1]
}

pub(super) fn rule_ops(context: &mut RuntimeContext<'_>) -> Option<Vec<RuleOp>> {
    let RuntimeContext {
        managers,
        pool,
        subscriber,
        determinism,
        ..
    } = context;
    let origin = super::command_origin(subscriber)?;
    let owner_uid = subscriber.owner_uid;
    let catalog = managers.catalog();
    let pool = pool.runtime_view(managers);
    let allies = pool.main_allies(owner_uid);
    let mut ops = Vec::new();
    for (index, original, source) in managers.card.refilled_hand() {
        if original.uid != Some(owner_uid) {
            continue;
        }
        let rank = catalog.card_skill_rank(original);
        if rank <= 0 {
            continue;
        }
        let candidates = allies
            .iter()
            .filter(|ally| ally.uid != owner_uid && managers.hp.current(ally.uid) > 0)
            .flat_map(|ally| {
                [&ally.skill_group1, &ally.skill_group2]
                    .into_iter()
                    .filter_map(move |group| {
                        let skill = *group
                            .iter()
                            .find(|&&skill| catalog.skill_rank(skill) == rank)?;
                        card_for_target(ally, skill)
                    })
            })
            .collect::<Vec<_>>();
        if let Some(choice) = determinism.refill_conversion_index(index, source, &candidates) {
            ops.push(RuleOp::Command(BattleCommand::Card(
                CardCommand::ConvertRefilled(CardConvertRefilled {
                    origin,
                    owner_uid,
                    index,
                    card: candidates[choice].clone(),
                    team_type: subscriber.team_type,
                }),
            )));
        }
    }
    Some(ops)
}
