use anyhow::Result;

pub(crate) fn current(catalog: crate::catalog::BattleCatalog) -> Result<FightVersion> {
    match catalog.fight_version() {
        crate::catalog::ConfiguredFightVersion::Missing => {
            Err(anyhow::anyhow!("FightVersion config 1707 is missing"))
        }
        crate::catalog::ConfiguredFightVersion::Invalid => Err(anyhow::anyhow!(
            "FightVersion config 1707 is not an integer"
        )),
        crate::catalog::ConfiguredFightVersion::Value(version) => FightVersion::try_from(version),
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FightVersion {
    #[default]
    V6,
    V7,
}

impl TryFrom<i32> for FightVersion {
    type Error = anyhow::Error;

    fn try_from(value: i32) -> Result<Self> {
        match value {
            6 => Ok(Self::V6),
            7 => Ok(Self::V7),
            value => Err(anyhow::anyhow!("FightVersion({value})")),
        }
    }
}

impl FightVersion {
    pub(crate) fn declared(value: Option<i32>) -> Option<Self> {
        value.and_then(|value| Self::try_from(value).ok())
    }

    pub(crate) const fn as_i32(self) -> i32 {
        match self {
            Self::V6 => 6,
            Self::V7 => 7,
        }
    }

    pub(crate) const fn writes_reduce_hp(self) -> bool {
        match self {
            Self::V6 => false,
            Self::V7 => true,
        }
    }

    pub(crate) const fn uses_absolute_round_numbers(self) -> bool {
        match self {
            Self::V6 => false,
            Self::V7 => true,
        }
    }

    pub(crate) const fn default_absorb_layout(self) -> AbsorbHurtMapLayout {
        match self {
            Self::V6 => AbsorbHurtMapLayout::TwoMaps,
            Self::V7 => AbsorbHurtMapLayout::ThreeMaps,
        }
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AbsorbHurtMapLayout {
    TwoMaps,
    #[default]
    ThreeMaps,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum FightWireSchema {
    #[default]
    Legacy,
    V3_9,
    V4_0,
}

impl FightWireSchema {
    pub(crate) const fn includes_immunity_from_type(self) -> bool {
        matches!(self, Self::V3_9 | Self::V4_0)
    }

    pub(crate) const fn includes_buff_act_heal_id(self) -> bool {
        matches!(self, Self::V4_0)
    }

    pub(crate) const fn includes_qte_skill_dmg(self) -> bool {
        matches!(self, Self::V4_0)
    }

    pub(crate) const fn includes_monster_change_status_update(self) -> bool {
        matches!(self, Self::V4_0)
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct WireProfile {
    pub(crate) version: FightVersion,
    pub(crate) absorb: AbsorbHurtMapLayout,
    pub(crate) schema: FightWireSchema,
}

#[cfg(test)]
mod tests;
