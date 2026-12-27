use super::*;
use crate::engine::event::payload::HealResolvedEvent;

#[test]
fn active_skill_attribution_keeps_passive_healing_separate() {
    let heal = |cast| {
        BattleEvent::HealResolved(HealResolvedEvent {
            source_uid: 11,
            target_uid: 10,
            amount: 100,
            cast,
            from_buff: false,
        })
    };
    let passive = heal(Some(HealCast::Passive));
    let mut events = vec![passive.clone(), heal(None)];
    let mut groups = vec![events.clone()];
    attach(&mut events, &mut groups, Some(1), &SkillOpTrigger::Active);
    let expected = [passive, heal(Some(HealCast::Direct(1)))];
    assert_eq!(events, expected);
    assert_eq!(groups[0], expected);
    assert_eq!(HealCast::Passive.skill_id(), None);
}
