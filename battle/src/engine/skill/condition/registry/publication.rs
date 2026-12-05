use crate::engine::{
    event::{payload::BattleEvent, subscription::PublicationPhase},
    fight::versions::FightVersion,
    manager::{BattleManagers, field::FieldChangeKind},
    skill::{
        condition::ParsedConditionKind, effect::SkillEffectCatalog, subscriber::SkillSubscriber,
    },
};

#[derive(Debug, Clone, Copy)]
pub(crate) enum PublicationRule {
    TimedArrayDeployment,
}

pub(crate) fn phase(
    subscriber: &SkillSubscriber,
    event: &BattleEvent,
    managers: &BattleManagers,
    catalog: &SkillEffectCatalog,
) -> PublicationPhase {
    let BattleEvent::FieldChanged(change) = event else {
        return subscriber.key.publication;
    };
    let key = subscriber.key.definition;
    let rule = super::find_key(key.opcode, key.type_name)
        .and_then(|definition| definition.publication_rule);
    match rule {
        Some(PublicationRule::TimedArrayDeployment)
            if managers.fight_version() == FightVersion::V7
                && change.kind == FieldChangeKind::Deployed
                && managers.catalog().uses_array_duration(change.field_id)
                && subscriber.slot_index.is_some_and(|index| {
                    catalog
                        .get(subscriber.skill_id)
                        .and_then(|effect| effect.slots.get(index))
                        .is_some_and(|slot| {
                            slot.conditions.iter().any(|condition| {
                                matches!(&condition.kind, ParsedConditionKind::AddedMagicCircle(ids)
                                if ids.as_slice() == [change.field_id])
                            })
                        })
                }) =>
        {
            PublicationPhase::BeforePublish
        }
        _ => subscriber.key.publication,
    }
}
