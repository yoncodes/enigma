use super::RoundDeterminism;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HiddenMoxieBoundary {
    Settlement,
    Refill,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HiddenEnemyMoxieGrant {
    pub boundary: HiddenMoxieBoundary,
    pub owner_uid: i64,
    pub delta: i32,
}

impl RoundDeterminism {
    pub fn replace_hidden_enemy_moxie(
        &mut self,
        grants: impl IntoIterator<Item = HiddenEnemyMoxieGrant>,
    ) {
        self.hidden_enemy_moxie = grants.into_iter().collect();
    }

    pub(crate) fn take_hidden_enemy_moxie(
        &mut self,
        boundary: HiddenMoxieBoundary,
    ) -> Vec<(i64, i32)> {
        let mut taken = Vec::new();
        self.hidden_enemy_moxie.retain(|grant| {
            if grant.boundary == boundary {
                taken.push((grant.owner_uid, grant.delta));
                false
            } else {
                true
            }
        });
        taken
    }
}
