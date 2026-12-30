#[cfg(test)]
use sonettobuf::effect_type_enum::EffectType;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HaloKind {
    Base,
    Master,
    Slave,
    LayerMaster,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HaloScope {
    AlliedTeam,
    OtherAllies,
    OpposingTeam,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HaloCarrier {
    pub kind: HaloKind,
    pub scope: HaloScope,
    pub opcode: i32,
    pub type_name: &'static str,
    pub linked_buff_id: Option<i32>,
    pub career_filter: Option<i32>,
}

#[cfg(test)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HaloMarker {
    pub effect_type: EffectType,
}

pub fn carriers(catalog: crate::catalog::BattleCatalog, buff_id: i32) -> Vec<HaloCarrier> {
    catalog
        .buff_feature_tokens(buff_id)
        .into_iter()
        .filter_map(|token| {
            let mut parts = token.split('#');
            let opcode = parts.next()?.parse().ok()?;
            let definition = catalog.buff_act_definition(opcode)?;
            let scope = match parts.next()?.parse().ok()? {
                1 => HaloScope::AlliedTeam,
                2 => HaloScope::OtherAllies,
                3 => HaloScope::OpposingTeam,
                _ => return None,
            };
            let linked_buff_id = parts.next()?.parse().ok().filter(|id| *id > 0);
            let career_filter = parts
                .nth(2)
                .and_then(|value| value.parse().ok())
                .filter(|career| *career > 0);
            match definition.kind {
                crate::engine::skill::buff_act::registry::BuffActKind::HaloBase => {
                    Some(HaloCarrier {
                        kind: HaloKind::Base,
                        scope,
                        opcode,
                        type_name: definition.key.type_name,
                        linked_buff_id,
                        career_filter: None,
                    })
                }
                crate::engine::skill::buff_act::registry::BuffActKind::MasterHalo => {
                    Some(HaloCarrier {
                        kind: HaloKind::Master,
                        scope,
                        opcode,
                        type_name: definition.key.type_name,
                        linked_buff_id,
                        career_filter,
                    })
                }
                crate::engine::skill::buff_act::registry::BuffActKind::LayerMasterHalo => {
                    Some(HaloCarrier {
                        kind: HaloKind::LayerMaster,
                        scope,
                        opcode,
                        type_name: definition.key.type_name,
                        linked_buff_id,
                        career_filter: None,
                    })
                }
                _ => None,
            }
        })
        .collect()
}

#[cfg(test)]
pub fn fanout_markers(catalog: crate::catalog::BattleCatalog, buff_id: i32) -> Vec<HaloMarker> {
    catalog
        .buff_feature_tokens(buff_id)
        .into_iter()
        .filter_map(|token| {
            let opcode = token.split('#').next()?.parse().ok()?;
            let effect_type = match catalog.buff_act_definition(opcode)?.kind {
                crate::engine::skill::buff_act::registry::BuffActKind::HaloBase => {
                    EffectType::Haloslave
                }
                crate::engine::skill::buff_act::registry::BuffActKind::MasterHalo
                | crate::engine::skill::buff_act::registry::BuffActKind::LayerMasterHalo => {
                    EffectType::Layerslavehalo
                }
                crate::engine::skill::buff_act::registry::BuffActKind::SlaveHalo => {
                    EffectType::Slavehalo
                }
                _ => return None,
            };
            Some(HaloMarker { effect_type })
        })
        .collect()
}

pub fn has_layer_master(catalog: crate::catalog::BattleCatalog, buff_id: i32) -> bool {
    catalog
        .buff_feature_tokens(buff_id)
        .into_iter()
        .any(|token| {
            token
                .split('#')
                .next()
                .and_then(|opcode| opcode.parse().ok())
                .and_then(|opcode| catalog.buff_act_definition(opcode))
                .is_some_and(|definition| {
                    definition.kind
                        == crate::engine::skill::buff_act::registry::BuffActKind::LayerMasterHalo
                })
        })
}

pub(crate) fn is_force_field(catalog: crate::catalog::BattleCatalog, buff_id: i32) -> bool {
    use crate::engine::skill::buff_act::registry::BuffActKind;

    catalog
        .buff_feature_tokens(buff_id)
        .into_iter()
        .any(|token| {
            let mut args = token.split('#');
            let kind = args
                .next()
                .and_then(|opcode| opcode.parse().ok())
                .and_then(|opcode| catalog.buff_act_definition(opcode))
                .map(|definition| definition.kind);
            match kind {
                Some(BuffActKind::LayerMasterHalo) => true,
                Some(BuffActKind::MoxieMightField) => {
                    crate::engine::skill::buff_act::registry::resolve_feature(
                        Some(catalog.game_data()),
                        &token,
                    )
                    .is_some_and(|feature| feature.arguments_supported)
                }
                Some(BuffActKind::MasterHalo) => matches!(
                    (args.next(), args.next(), args.next(), args.next(), args.next()),
                    (Some(scope), Some(linked), _, None | Some("0"), None)
                        if matches!(scope, "1" | "2" | "3")
                            && linked.parse::<i32>().is_ok_and(|id| id > 0)
                ),
                _ => false,
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halo_base_uses_allied_team_scope_and_its_own_wire_marker() {
        crate::test_support::init_config();
        let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());

        assert_eq!(
            carriers(catalog, 109320111),
            vec![HaloCarrier {
                kind: HaloKind::Base,
                scope: HaloScope::AlliedTeam,
                opcode: 704,
                type_name: "HaloBase",
                linked_buff_id: None,
                career_filter: None,
            }]
        );
        assert_eq!(
            fanout_markers(catalog, 109320111),
            vec![HaloMarker {
                effect_type: EffectType::Haloslave,
            }]
        );
    }

    #[test]
    fn master_halo_parses_optional_career_filter() {
        crate::test_support::init_config();
        let catalog = crate::catalog::BattleCatalog::new(crate::test_support::game_data());

        assert_eq!(
            carriers(catalog, 31540115),
            vec![HaloCarrier {
                kind: HaloKind::Master,
                scope: HaloScope::AlliedTeam,
                opcode: 771,
                type_name: "MasterHalo",
                linked_buff_id: Some(31540116),
                career_filter: Some(3),
            }]
        );
    }
}
