-- Migration 0002: Enable Row Level Security (RLS) on all public tables (Defense in Depth)
--
-- Daynook's Rust backend connects as the privileged database owner role (`postgres`)
-- over `DATABASE_URL` and enforces strict per-user isolation in application queries.
-- Enabling RLS with NO permissive policies for `anon` or `authenticated` ensures that
-- when hosted on Supabase PostgreSQL, none of these tables can be accessed directly
-- through Supabase's PostgREST Data API, while remaining 100% compatible with local PostgreSQL.

ALTER TABLE users ENABLE ROW LEVEL SECURITY;
ALTER TABLE refresh_tokens ENABLE ROW LEVEL SECURITY;
ALTER TABLE password_reset_tokens ENABLE ROW LEVEL SECURITY;
ALTER TABLE user_preferences ENABLE ROW LEVEL SECURITY;
ALTER TABLE life_areas ENABLE ROW LEVEL SECURITY;
ALTER TABLE goals ENABLE ROW LEVEL SECURITY;
ALTER TABLE goal_steps ENABLE ROW LEVEL SECURITY;
ALTER TABLE recurrence_rules ENABLE ROW LEVEL SECURITY;
ALTER TABLE tasks ENABLE ROW LEVEL SECURITY;
ALTER TABLE subtasks ENABLE ROW LEVEL SECURITY;
ALTER TABLE daily_notes ENABLE ROW LEVEL SECURITY;
ALTER TABLE habits ENABLE ROW LEVEL SECURITY;
ALTER TABLE habit_logs ENABLE ROW LEVEL SECURITY;
ALTER TABLE weekly_plans ENABLE ROW LEVEL SECURITY;
ALTER TABLE weekly_day_notes ENABLE ROW LEVEL SECURITY;
ALTER TABLE yearly_plans ENABLE ROW LEVEL SECURITY;
ALTER TABLE yearly_month_items ENABLE ROW LEVEL SECURITY;
ALTER TABLE yearly_month_subtasks ENABLE ROW LEVEL SECURITY;
ALTER TABLE focus_sessions ENABLE ROW LEVEL SECURITY;
ALTER TABLE audio_tracks ENABLE ROW LEVEL SECURITY;
ALTER TABLE favorite_audios ENABLE ROW LEVEL SECURITY;
ALTER TABLE feedback_submissions ENABLE ROW LEVEL SECURITY;
ALTER TABLE sync_operations ENABLE ROW LEVEL SECURITY;
