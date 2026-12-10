ALTER TABLE user_sp_pool_up_heroes
    ADD COLUMN selection_position INTEGER NOT NULL DEFAULT 0;

WITH positions AS MATERIALIZED (
    SELECT rowid AS choice_id,
           ROW_NUMBER() OVER (PARTITION BY user_id, pool_id ORDER BY rowid) - 1 AS position
    FROM user_sp_pool_up_heroes
)
UPDATE user_sp_pool_up_heroes
SET selection_position = positions.position
FROM positions
WHERE user_sp_pool_up_heroes.rowid = positions.choice_id;
