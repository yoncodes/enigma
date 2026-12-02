use anyhow::Result;
use sqlx::{SqliteConnection, SqlitePool};

use super::state::WeekwalkV2Seed;

const FINISHED: i32 = 1;
const PLATINUM: i32 = 4;

pub(super) struct PreviousSettlement {
    furthest: Option<(i32, i32, i32)>,
    layers: Vec<(i32, i32)>,
}

impl PreviousSettlement {
    pub(super) async fn load(
        conn: &mut SqliteConnection,
        user_id: i64,
        seed: &WeekwalkV2Seed,
        current_time_id: Option<i32>,
    ) -> Result<Self> {
        let battles: Vec<(i32, i32, i32, bool)> =
            if current_time_id.is_some() && current_time_id == seed.previous_time_id {
                sqlx::query_as(
                    "SELECT battle.layer_id, battle.battle_id, element.index_num,
                            COALESCE((SELECT MAX(cup.result) FROM user_weekwalk_v2_cups AS cup
                                      WHERE cup.user_id = battle.user_id
                                        AND cup.layer_id = battle.layer_id
                                        AND cup.battle_id = battle.battle_id), 0) = ?
                     FROM user_weekwalk_v2_battles AS battle
                     JOIN user_weekwalk_v2_elements AS element
                       ON element.user_id = battle.user_id
                      AND element.layer_id = battle.layer_id
                      AND element.element_id = battle.element_id
                     WHERE battle.user_id = ? AND battle.status = ?
                     ORDER BY element.index_num, battle.battle_id",
                )
                .bind(PLATINUM)
                .bind(user_id)
                .bind(FINISHED)
                .fetch_all(&mut *conn)
                .await?
            } else {
                Vec::new()
            };

        let mut furthest = None;
        let layers = seed
            .previous_layer_ids
            .iter()
            .map(|&layer| {
                let mut platinum = 0;
                for &(layer_id, battle_id, index, is_platinum) in &battles {
                    if layer_id == layer {
                        furthest = Some((layer, battle_id, index));
                        platinum += i32::from(is_platinum);
                    }
                }
                (layer, platinum)
            })
            .collect();
        Ok(Self { furthest, layers })
    }

    pub(super) async fn insert(self, conn: &mut SqliteConnection, user_id: i64) -> Result<()> {
        let (layer, battle, index) = self.furthest.unwrap_or_default();
        sqlx::query(
            "INSERT INTO user_weekwalk_v2_prev_settle
             (user_id, max_layer_id, max_battle_id, max_battle_index, show)
             VALUES (?, ?, ?, ?, ?)",
        )
        .bind(user_id)
        .bind(layer)
        .bind(battle)
        .bind(index)
        .bind(self.furthest.is_some())
        .execute(&mut *conn)
        .await?;
        for (layer_id, platinum) in self.layers {
            sqlx::query(
                "INSERT INTO user_weekwalk_v2_prev_settle_layers
                 (user_id, layer_id, platinum_cup_num) VALUES (?, ?, ?)",
            )
            .bind(user_id)
            .bind(layer_id)
            .bind(platinum)
            .execute(&mut *conn)
            .await?;
        }
        Ok(())
    }
}

pub async fn mark_previous_settlement_shown(pool: &SqlitePool, user_id: i64) -> Result<()> {
    sqlx::query("UPDATE user_weekwalk_v2_prev_settle SET show = 0 WHERE user_id = ?")
        .bind(user_id)
        .execute(pool)
        .await?;
    Ok(())
}
