use super::*;
use crate::engine::fight::rules::Side;

fn monster_sp_attribute(
    resistance: Option<MonsterResistances>,
    fight_version: FightVersion,
) -> HeroSpAttribute {
    let Some(resistance) = resistance else {
        return base_hero_sp_attribute(fight_version);
    };

    HeroSpAttribute {
        dizzy_resistances: Some(resistance.dizzy),
        sleep_resistances: Some(resistance.sleep),
        petrified_resistances: Some(resistance.petrified),
        frozen_resistances: Some(resistance.frozen),
        disarm_resistances: Some(resistance.disarm),
        forbid_resistances: Some(resistance.forbid),
        seal_resistances: Some(resistance.seal),
        cant_get_exskill_resistances: Some(resistance.cant_get_exskill),
        del_ex_point_resistances: Some(resistance.del_ex_point),
        stress_up_resistances: Some(resistance.stress_up),
        control_resilience: Some(resistance.control_resilience),
        del_ex_point_resilience: Some(resistance.del_ex_point_resilience),
        stress_up_resilience: Some(resistance.stress_up_resilience),
        charm_resistances: Some(resistance.charm),
        ..base_hero_sp_attribute(fight_version)
    }
}

pub(super) fn base_hero_sp_attribute(fight_version: FightVersion) -> HeroSpAttribute {
    let mut attribute = HeroSpAttribute {
        revive: Some(0),
        heal: Some(0),
        absorb: Some(0),
        defense_ignore: Some(0),
        clutch: Some(0),
        final_add_dmg: Some(0),
        final_drop_dmg: Some(0),
        normal_skill_rate: Some(0),
        play_add_rate: Some(0),
        play_drop_rate: Some(0),
        dizzy_resistances: Some(0),
        sleep_resistances: Some(0),
        petrified_resistances: Some(0),
        frozen_resistances: Some(0),
        disarm_resistances: Some(0),
        forbid_resistances: Some(0),
        seal_resistances: Some(0),
        cant_get_exskill_resistances: Some(0),
        del_ex_point_resistances: Some(0),
        stress_up_resistances: Some(0),
        control_resilience: Some(0),
        del_ex_point_resilience: Some(0),
        stress_up_resilience: Some(0),
        charm_resistances: Some(0),
        rebound_dmg: Some(0),
        extra_dmg: Some(0),
        reuse_dmg: Some(0),
        big_skill_rate: Some(0),
        clutch_dmg: Some(0),
        nowmal_dmg: Some(0),
        ..Default::default()
    };
    if fight_version == FightVersion::V7 {
        attribute.toughness_add = Some(0);
        attribute.toughness_drop = Some(0);
        attribute.multi_weak_dmg_add = Some(0);
        attribute.multi_weak_dmg_drop = Some(0);
        attribute.play_add_rate2 = Some(0);
        attribute.play_drop_rate2 = Some(0);
        attribute.device_skill_rate = Some(0);
    }
    attribute
}

impl BattleManagers {
    /// Projects manager-owned entity state into the response `Fight` snapshot.
    ///
    /// This is a serialization boundary, not a second mutation path.
    pub fn sync_entities(&self, fight: &mut Fight) {
        self.entity.sync_to_fight(fight);
        for entity in entities_mut(fight) {
            self.project_entity_state(entity);
        }
        for entity in fight
            .attacker
            .iter_mut()
            .chain(fight.defender.iter_mut())
            .filter_map(|team| team.assist_boss.as_mut())
        {
            self.project_entity_state(entity);
        }
        self.eureka.sync_fight(fight);
        self.assist_cooldown.sync_fight(fight);
        self.conduit.sync_fight(fight);
        self.fight_progress.sync_fight(fight);
        self.fight_task.sync_fight(fight);
        let features = self.buff.active_features(&self.hp);
        if let Some(attacker) = fight.attacker.as_mut() {
            attacker.heat_scale = self.heat_scale_snapshot(1, &features);
            attacker.qte_info = self.qte.wire_info(1);
            attacker.clue_area = self.clue.wire_info(1);
        }
        if let Some(defender) = fight.defender.as_mut() {
            defender.heat_scale = self.heat_scale_snapshot(2, &features);
            defender.qte_info = self.qte.wire_info(2);
            defender.clue_area = self.clue.wire_info(2);
        }
    }

    pub fn sync_reconnect_fight(&self, fight: &mut Fight) {
        self.sync_entities(fight);
        for entity in entities_mut(fight) {
            self.summon.sync_entity(entity);
        }
        self.indicator.sync_fight(fight);
        self.field.sync_fight(fight);
        let inspiration_energy = self
            .gauge
            .get(crate::engine::mechanic::impromptu::inspiration_key(
                emitter::UID,
            ))
            .map(|state| state.current);
        self.emitter.sync_fight(fight, inspiration_energy);
        for (team_type, team) in [(1, fight.attacker.as_mut()), (2, fight.defender.as_mut())] {
            let Some(team) = team else { continue };
            for special in team
                .player_entity
                .iter_mut()
                .chain(team.emitter.iter_mut())
                .chain(team.vorpalith.iter_mut())
                .chain(team.sp_fight_entities.iter_mut())
            {
                self.project_entity_state(special);
                self.summon.sync_entity(special);
                if let Some(uid) = special.uid {
                    self.eureka.sync_entity(uid, special);
                }
            }
            team.blood_pool = self
                .gauge
                .get(gauge::GaugeKey {
                    kind: gauge::GaugeKind::Bloodtithe,
                    owner: gauge::GaugeOwner::Team(team_type),
                })
                .map(|state| sonettobuf::FightBloodPool {
                    value: Some(state.current),
                    max: Some(state.max.unwrap_or_default()),
                });
            if let Some(energy) = self.gauge.get(gauge::GaugeKey {
                kind: gauge::GaugeKind::TeamEnergy,
                owner: gauge::GaugeOwner::Team(team_type),
            }) {
                team.energy = Some(energy.current);
            }
        }
        if let Some(attacker) = fight.attacker.as_mut() {
            attacker.power = Some(self.player.power());
            self.cloth_skill.project(&mut attacker.skill_infos);
            attacker.card_deck_size = Some(self.card.draw_pile().len() as i32);
        }
        if fight.cur_wave.is_some() || self.wave.current_wave() > 1 {
            fight.cur_wave = Some(self.wave.current_wave());
        }
    }

    fn heat_scale_snapshot(
        &self,
        team_type: i32,
        features: &[buff::ActiveBuffFeature],
    ) -> Option<sonettobuf::FightHeatScale> {
        let state = self
            .gauge
            .get(crate::engine::mechanic::lingering_glow::key(team_type))?;
        let crystal = features
            .iter()
            .find(|feature| {
                feature.team_type == team_type
                    && crate::engine::skill::buff_act::is_kind(
                        feature,
                        crate::engine::skill::buff_act::registry::BuffActKind::CrystalNotifySelect,
                    )
            })
            .map(|feature| self.emanation.counts(feature.owner_uid))
            .map(|[blue, purple, green]| blue * 100 + purple * 10 + green)
            .unwrap_or_default();
        Some(sonettobuf::FightHeatScale {
            value: Some(i64::from(state.current)),
            max: Some(i64::from(state.max.unwrap_or_default())),
            crystal: Some(crystal),
        })
    }

    pub(crate) fn entity_snapshot(&self, uid: i64) -> Option<FightEntityInfo> {
        let mut entity = self.entity.snapshot(uid)?;
        self.project_entity_state(&mut entity);
        self.eureka.sync_entity(uid, &mut entity);
        Some(entity)
    }

    fn project_entity_state(&self, entity: &mut FightEntityInfo) {
        let Some(uid) = entity.uid else { return };
        self.buff.sync_entity(entity);
        for link in self.buff.passive_skill_links_for(uid) {
            if !entity.passive_skill.contains(&link.skill_id) {
                entity.passive_skill.push(link.skill_id);
            }
        }
        self.project_primary_attributes(entity);
        self.hp.sync_entity(entity);
        self.toughness.sync_entity(entity);
        self.ex_point.sync_entity_configured(self.catalog(), entity);
        entity.ex_skill_point_change =
            Some(crate::engine::mechanic::card::CardMechanic.ultimate_cost_offset(self, uid));
        if let Some(qte_group) = self.entity.qte_skill_group(uid) {
            entity.qte_skill_group = Some(qte_group);
        }
    }

    pub(super) fn project_primary_attributes(&self, entity: &mut FightEntityInfo) {
        let (Some(uid), Some(attr)) = (entity.uid, entity.attr.as_mut()) else {
            return;
        };
        attr.attack = Some(self.origin_attribute(uid, crate::engine::entity::attr::AttrId::Attack));
        attr.defense =
            Some(self.origin_attribute(uid, crate::engine::entity::attr::AttrId::RealityDef));
        attr.mdefense =
            Some(self.origin_attribute(uid, crate::engine::entity::attr::AttrId::MentalDef));
        attr.technic = Some(
            self.origin_attribute(uid, crate::engine::entity::attr::AttrId::CriticalTechnique),
        );
    }

    pub(crate) fn sync_roster(&mut self, fight: &Fight) {
        self.buff.sync_roster(fight);
        let entity_order = self.entity.ordered_uids().collect::<Vec<_>>();
        self.buff.sync_entity_order(&entity_order);
    }

    pub fn ex_point_info(&self, _fight: &Fight) -> Vec<FightExPointInfo> {
        self.entity
            .ordered_uids()
            .filter(|uid| self.entity.roster_lane(*uid) != Some(entity::RosterLane::Inactive))
            .map(|uid| FightExPointInfo {
                uid: Some(uid),
                ex_point: Some(self.ex_point.get(uid)),
                power_infos: self.eureka.power_infos(uid),
                current_hp: Some(self.hp.current(uid)),
                ex_point_type: Some(self.ex_point.kind(uid)),
            })
            .collect()
    }

    pub(crate) fn settled_playmode_increase(&self, uid: i64) -> i32 {
        use crate::engine::entity::attr::AttrId;

        let attr = AttrId::PlaymodeDmgIncrease;
        self.attribute.get(uid, attr)
            + self.outgoing_loss_rate.rate(uid)
            + persistent_attribute_delta(
                &self.buff,
                &self.hp,
                uid,
                attr,
                DynamicAttributes::ExcludeSettledLoss,
            )
    }

    pub(crate) fn hero_sp_attributes(
        &self,
        fight: &Fight,
        wire_schema: crate::engine::fight::versions::FightWireSchema,
    ) -> Vec<FightHeroSpAttributeInfo> {
        use crate::engine::entity::attr::AttrId;

        let fight_version = self.fight_version;
        let catalog = self.catalog();
        let field_attributes: Vec<_> = self
            .field
            .team_attributes(catalog, Side::Defender.team_type())
            .collect();
        entities(fight)
            .filter(|entity| Side::Defender.is(entity.team_type))
            .filter(|entity| entity.uid.is_some_and(|uid| self.hp.current(uid) > 0))
            .filter_map(|entity| {
                let uid = entity.uid?;
                let mut attribute = monster_sp_attribute(
                    catalog.monster_resistances(entity.model_id?),
                    fight_version,
                );
                let field_adjusted = |attr| {
                    let field_delta = field_attributes
                        .iter()
                        .filter_map(|&(configured_attr, delta)| {
                            (configured_attr == attr as i32).then_some(delta)
                        })
                        .sum();
                    self.origin_attribute(uid, attr).saturating_add(field_delta)
                };
                attribute.revive = Some(field_adjusted(AttrId::DmgHeal));
                attribute.heal = Some(field_adjusted(AttrId::HealingDone));
                attribute.absorb = Some(field_adjusted(AttrId::LeechRate));
                attribute.defense_ignore = Some(field_adjusted(AttrId::Penetration));
                attribute.clutch = Some(field_adjusted(AttrId::UltimateMight));
                attribute.final_add_dmg = Some(field_adjusted(AttrId::FinalDmgBonus));
                attribute.final_drop_dmg = Some(field_adjusted(AttrId::FinalDmgReduction));
                attribute.normal_skill_rate = Some(field_adjusted(AttrId::IncantationMight));
                attribute.play_add_rate = Some(self.settled_playmode_increase(uid));
                attribute.play_drop_rate = Some(field_adjusted(AttrId::PlaymodeDmgImmunity));
                attribute.rebound_dmg = Some(field_adjusted(AttrId::ReboundDmg));
                attribute.extra_dmg = Some(field_adjusted(AttrId::ExtraDmg));
                attribute.reuse_dmg = Some(field_adjusted(AttrId::ReuseDmg));
                attribute.device_skill_rate = (fight_version == FightVersion::V7)
                    .then(|| field_adjusted(AttrId::ConduitMight));
                let qte_skill_dmg_add = field_adjusted(AttrId::PursuitDmgBonus);
                if wire_schema.includes_qte_skill_dmg() || qte_skill_dmg_add != 0 {
                    attribute.qte_skill_dmg_add = Some(qte_skill_dmg_add);
                }
                let qte_skill_dmg_reduce = field_adjusted(AttrId::PursuitDmgReduction);
                if wire_schema.includes_qte_skill_dmg() || qte_skill_dmg_reduce != 0 {
                    attribute.qte_skill_dmg_reduce = Some(qte_skill_dmg_reduce);
                }
                Some(FightHeroSpAttributeInfo {
                    uid: Some(uid),
                    attribute: Some(attribute),
                })
            })
            .collect()
    }

    pub fn faith_ex_point_uids(&self, team_type: i32) -> Vec<i64> {
        self.buff
            .alive_team_uids(team_type, &self.hp)
            .into_iter()
            .filter(|uid| self.ex_point.kind(*uid) == ExPointKind::Faith.as_wire())
            .collect()
    }
}
