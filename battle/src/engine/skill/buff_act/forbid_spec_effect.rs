// Only Dream Visit has an unambiguous card-category contract. Neither
// effect tag 11 nor the presence of all ordinary tags establishes a seal.
const DREAM_VISIT_EFFECTS: &[i32] = &[1, 2, 3, 4, 5, 6, 7, 9];

pub(super) fn supports(args: &[i32]) -> bool {
    args == DREAM_VISIT_EFFECTS
}

pub(super) fn blocks(effect_tag: i32, is_big_skill: bool) -> bool {
    !is_big_skill && DREAM_VISIT_EFFECTS.contains(&effect_tag)
}
