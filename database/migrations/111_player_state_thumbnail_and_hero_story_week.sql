ALTER TABLE player_state ADD COLUMN main_thumbnail BOOLEAN NOT NULL DEFAULT 0;
ALTER TABLE player_state ADD COLUMN hero_story_week_progress INTEGER NOT NULL DEFAULT 0;
ALTER TABLE player_state ADD COLUMN hero_story_week_has_get BOOLEAN NOT NULL DEFAULT 0;
