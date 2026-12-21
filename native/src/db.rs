use crate::models::*;
use crate::paths;
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashMap;

const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS categories (
    id   INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE
);
CREATE TABLE IF NOT EXISTS tags (
    id   INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL UNIQUE
);
CREATE TABLE IF NOT EXISTS clips (
    id            INTEGER PRIMARY KEY AUTOINCREMENT,
    url           TEXT NOT NULL,
    title         TEXT,
    thumbnail_url TEXT,
    comment       TEXT,
    category_id   INTEGER REFERENCES categories(id) ON DELETE SET NULL,
    is_favorite   INTEGER NOT NULL DEFAULT 0,
    embedding     BLOB,
    created_at    TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE TABLE IF NOT EXISTS clip_tags (
    clip_id INTEGER NOT NULL REFERENCES clips(id) ON DELETE CASCADE,
    tag_id  INTEGER NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY (clip_id, tag_id)
);
CREATE TABLE IF NOT EXISTS tasks (
    id         INTEGER PRIMARY KEY AUTOINCREMENT,
    title      TEXT NOT NULL,
    is_done    INTEGER NOT NULL DEFAULT 0,
    clip_id    INTEGER REFERENCES clips(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE TABLE IF NOT EXISTS notes (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    title        TEXT NOT NULL,
    body         TEXT,
    is_done      INTEGER NOT NULL DEFAULT 0,
    completed_at TEXT,
    created_at   TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at   TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE TABLE IF NOT EXISTS note_clips (
    note_id INTEGER NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
    clip_id INTEGER NOT NULL REFERENCES clips(id) ON DELETE CASCADE,
    PRIMARY KEY (note_id, clip_id)
);
CREATE TABLE IF NOT EXISTS settings (
    key   TEXT PRIMARY KEY,
    value TEXT
);
CREATE TABLE IF NOT EXISTS profile_picks (
    clip_id  INTEGER PRIMARY KEY REFERENCES clips(id) ON DELETE CASCADE,
    position INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS projects (
    id          INTEGER PRIMARY KEY AUTOINCREMENT,
    name        TEXT NOT NULL,
    description TEXT,
    is_done     INTEGER NOT NULL DEFAULT 0,
    done_snapshot TEXT,
    notes_done_snapshot TEXT,
    created_at  TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE TABLE IF NOT EXISTS project_clips (
    project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    clip_id    INTEGER NOT NULL REFERENCES clips(id) ON DELETE CASCADE,
    PRIMARY KEY (project_id, clip_id)
);
CREATE TABLE IF NOT EXISTS project_notes (
    project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    note_id    INTEGER NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
    PRIMARY KEY (project_id, note_id)
);
CREATE TABLE IF NOT EXISTS project_tasks (
    project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    task_id    INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    PRIMARY KEY (project_id, task_id)
);
CREATE TABLE IF NOT EXISTS task_notes (
    task_id INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    note_id INTEGER NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
    PRIMARY KEY (task_id, note_id)
);
CREATE TABLE IF NOT EXISTS project_assistant_messages (
    id                 INTEGER PRIMARY KEY AUTOINCREMENT,
    project_id         INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    role               TEXT NOT NULL CHECK(role IN ('user', 'assistant')),
    content            TEXT NOT NULL,
    provider           TEXT,
    model              TEXT,
    scope              TEXT NOT NULL DEFAULT 'project' CHECK(scope IN ('project', 'all')),
    context_item_count INTEGER NOT NULL DEFAULT 0,
    sources_json       TEXT NOT NULL DEFAULT '[]',
    created_at         TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE TABLE IF NOT EXISTS ai_action_permissions (
    operation   TEXT PRIMARY KEY,
    mode        TEXT NOT NULL CHECK(mode = 'always'),
    updated_at  TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE TABLE IF NOT EXISTS project_assistant_action_proposals (
    id          TEXT PRIMARY KEY,
    project_id  INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    operation   TEXT NOT NULL,
    action_json TEXT NOT NULL,
    created_at  TEXT NOT NULL DEFAULT (datetime('now')),
    resolved_at TEXT
);
CREATE INDEX IF NOT EXISTS idx_clips_category ON clips(category_id);
CREATE INDEX IF NOT EXISTS idx_clip_tags_tag  ON clip_tags(tag_id);
CREATE INDEX IF NOT EXISTS idx_tasks_clip    ON tasks(clip_id);
CREATE INDEX IF NOT EXISTS idx_note_clips_note ON note_clips(note_id);
CREATE INDEX IF NOT EXISTS idx_note_clips_clip ON note_clips(clip_id);
CREATE INDEX IF NOT EXISTS idx_project_tasks_task ON project_tasks(task_id);
CREATE INDEX IF NOT EXISTS idx_project_assistant_messages_project ON project_assistant_messages(project_id, id);
CREATE INDEX IF NOT EXISTS idx_project_assistant_proposals_project ON project_assistant_action_proposals(project_id, created_at);
"#;

const MIGRATIONS: &str = r#"
CREATE TABLE IF NOT EXISTS project_clips (
    project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    clip_id    INTEGER NOT NULL REFERENCES clips(id) ON DELETE CASCADE,
    PRIMARY KEY (project_id, clip_id)
);
CREATE TABLE IF NOT EXISTS project_notes (
    project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    note_id    INTEGER NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
    PRIMARY KEY (project_id, note_id)
);
CREATE TABLE IF NOT EXISTS project_tasks (
    project_id INTEGER NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    task_id    INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    PRIMARY KEY (project_id, task_id)
);
CREATE TABLE IF NOT EXISTS task_notes (
    task_id INTEGER NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    note_id INTEGER NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
    PRIMARY KEY (task_id, note_id)
);
INSERT OR IGNORE INTO project_clips(project_id, clip_id)
    SELECT project_id, id FROM clips WHERE project_id IS NOT NULL;
INSERT OR IGNORE INTO project_notes(project_id, note_id)
    SELECT project_id, id FROM notes WHERE project_id IS NOT NULL;
INSERT OR IGNORE INTO task_notes(task_id, note_id)
    SELECT task_id, id FROM notes WHERE task_id IS NOT NULL;
INSERT OR IGNORE INTO project_tasks(project_id, task_id)
    SELECT project_id, id FROM tasks WHERE project_id IS NOT NULL;
CREATE INDEX IF NOT EXISTS idx_clips_project ON clips(project_id);
CREATE INDEX IF NOT EXISTS idx_tasks_project ON tasks(project_id);
CREATE INDEX IF NOT EXISTS idx_notes_project ON notes(project_id);
CREATE INDEX IF NOT EXISTS idx_project_clips_clip ON project_clips(clip_id);
CREATE INDEX IF NOT EXISTS idx_project_notes_note ON project_notes(note_id);
CREATE INDEX IF NOT EXISTS idx_project_tasks_task ON project_tasks(task_id);
CREATE INDEX IF NOT EXISTS idx_task_notes_note ON task_notes(note_id);
"#;

pub fn open_connection() -> rusqlite::Result<Connection> {
    let path = paths::db_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let conn = Connection::open(path)?;
    conn.execute_batch("PRAGMA foreign_keys = ON; PRAGMA busy_timeout = 30000;")?;
    Ok(conn)
}

fn table_columns(conn: &Connection, table: &str) -> Vec<String> {
    let mut cols = Vec::new();
    if let Ok(mut stmt) = conn.prepare(&format!("PRAGMA table_info({table})")) {
        if let Ok(rows) = stmt.query_map([], |row| row.get::<_, String>(1)) {
            for c in rows.flatten() {
                cols.push(c);
            }
        }
    }
    cols
}

fn ensure_column(conn: &Connection, table: &str, column: &str, alter_sql: &str) -> rusqlite::Result<()> {
    let cols = table_columns(conn, table);
    if !cols.iter().any(|c| c == column) {
        conn.execute_batch(alter_sql)?;
    }
    Ok(())
}

pub fn init_db(conn: &Connection) -> rusqlite::Result<()> {
    let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap_or(0);
    if version >= 1 {
        return Ok(());
    }
    conn.pragma_update(None, "journal_mode", "WAL")?;
    conn.pragma_update(None, "synchronous", "NORMAL")?;
    conn.execute_batch(SCHEMA)?;
    // Additive migrations matching the Python app's schema evolution.
    ensure_column(conn, "notes", "task_id", "ALTER TABLE notes ADD COLUMN task_id INTEGER REFERENCES tasks(id) ON DELETE SET NULL")?;
    ensure_column(conn, "tasks", "due_date", "ALTER TABLE tasks ADD COLUMN due_date TEXT")?;
    ensure_column(conn, "tasks", "priority", "ALTER TABLE tasks ADD COLUMN priority INTEGER")?;
    ensure_column(conn, "tasks", "completed_at", "ALTER TABLE tasks ADD COLUMN completed_at TEXT")?;
    ensure_column(conn, "clips", "clip_type", "ALTER TABLE clips ADD COLUMN clip_type TEXT DEFAULT 'url'")?;
    ensure_column(conn, "clips", "file_ref", "ALTER TABLE clips ADD COLUMN file_ref TEXT")?;
    ensure_column(conn, "clips", "file_size", "ALTER TABLE clips ADD COLUMN file_size INTEGER")?;
    ensure_column(conn, "clips", "project_id", "ALTER TABLE clips ADD COLUMN project_id INTEGER REFERENCES projects(id) ON DELETE SET NULL")?;
    ensure_column(conn, "clips", "is_folder", "ALTER TABLE clips ADD COLUMN is_folder INTEGER NOT NULL DEFAULT 0")?;
    ensure_column(conn, "tasks", "project_id", "ALTER TABLE tasks ADD COLUMN project_id INTEGER REFERENCES projects(id) ON DELETE SET NULL")?;
    ensure_column(conn, "notes", "project_id", "ALTER TABLE notes ADD COLUMN project_id INTEGER REFERENCES projects(id) ON DELETE SET NULL")?;
    ensure_column(conn, "notes", "is_done", "ALTER TABLE notes ADD COLUMN is_done INTEGER NOT NULL DEFAULT 0")?;
    ensure_column(conn, "notes", "completed_at", "ALTER TABLE notes ADD COLUMN completed_at TEXT")?;
    ensure_column(conn, "projects", "is_done", "ALTER TABLE projects ADD COLUMN is_done INTEGER NOT NULL DEFAULT 0")?;
    ensure_column(conn, "projects", "done_snapshot", "ALTER TABLE projects ADD COLUMN done_snapshot TEXT")?;
    ensure_column(conn, "projects", "notes_done_snapshot", "ALTER TABLE projects ADD COLUMN notes_done_snapshot TEXT")?;
    conn.execute_batch(MIGRATIONS)?;
    conn.pragma_update(None, "user_version", 1)?;
    Ok(())
}

fn get_setting_str(conn: &Connection, key: &str, default: &str) -> String {
    conn.query_row("SELECT value FROM settings WHERE key = ?", params![key], |r| r.get::<_, Option<String>>(0))
        .optional()
        .ok()
        .flatten()
        .flatten()
        .unwrap_or_else(|| default.to_string())
}

pub fn load_settings(conn: &Connection) -> HashMap<String, String> {
    let mut map = HashMap::new();
    if let Ok(mut stmt) = conn.prepare("SELECT key, value FROM settings") {
        if let Ok(rows) = stmt.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<String>>(1)?))) {
            for (k, v) in rows.flatten() {
                map.insert(k, v.unwrap_or_default());
            }
        }
    }
    map
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO settings(key, value) VALUES(?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

pub fn load_all(conn: &Connection) -> rusqlite::Result<AppData> {
    let mut data = AppData::default();

    let mut stmt = conn.prepare("SELECT id, name FROM categories ORDER BY name")?;
    data.categories = stmt.query_map([], |r| Ok(Category { id: r.get(0)?, name: r.get(1)? }))?
        .collect::<Result<Vec<_>, _>>()?;
    let cat_names: HashMap<i64, String> = data.categories.iter().map(|c| (c.id, c.name.clone())).collect();

    let mut stmt = conn.prepare("SELECT id, name FROM tags ORDER BY name")?;
    data.tags = stmt.query_map([], |r| Ok(TagOut { id: r.get(0)?, name: r.get(1)? }))?
        .collect::<Result<Vec<_>, _>>()?;
    let tag_names: HashMap<i64, String> = data.tags.iter().map(|t| (t.id, t.name.clone())).collect();

    let mut tags_by_clip: HashMap<i64, Vec<TagOut>> = HashMap::new();
    {
        let mut stmt = conn.prepare("SELECT clip_id, tag_id FROM clip_tags ORDER BY tag_id")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?;
        for row in rows {
            let (cid, tid) = row?;
            if let Some(name) = tag_names.get(&tid) {
                tags_by_clip.entry(cid).or_default().push(TagOut { id: tid, name: name.clone() });
            }
        }
        for tags in tags_by_clip.values_mut() {
            tags.sort_by(|a, b| a.name.cmp(&b.name));
        }
    }
    let mut projects_by_clip: HashMap<i64, Vec<i64>> = HashMap::new();
    {
        let mut stmt = conn.prepare("SELECT project_id, clip_id FROM project_clips ORDER BY project_id")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?;
        for row in rows {
            let (pid, cid) = row?;
            projects_by_clip.entry(cid).or_default().push(pid);
        }
    }

    {
        let mut stmt = conn.prepare(
            "SELECT id, url, title, thumbnail_url, comment, category_id, is_favorite, created_at, \
             clip_type, file_ref, file_size, project_id, is_folder FROM clips \
             ORDER BY datetime(created_at) DESC, id DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            let category_id: Option<i64> = r.get(5)?;
            let id: i64 = r.get(0)?;
            Ok(Clip {
                id,
                url: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                title: r.get(2)?,
                thumbnail_url: r.get(3)?,
                comment: r.get(4)?,
                category_id,
                category: category_id.and_then(|cid| cat_names.get(&cid).cloned()),
                is_favorite: r.get::<_, i64>(6)? != 0,
                created_at: r.get::<_, Option<String>>(7)?.unwrap_or_default(),
                clip_type: r.get(8)?,
                file_ref: r.get(9)?,
                file_size: r.get(10)?,
                project_id: r.get(11)?,
                is_folder: r.get::<_, i64>(12)? != 0,
                project_ids: Vec::new(),
                tags: Vec::new(),
            })
        })?;
        for row in rows {
            let mut clip = row?;
            clip.tags = tags_by_clip.remove(&clip.id).unwrap_or_default();
            clip.project_ids = projects_by_clip.remove(&clip.id).unwrap_or_default();
            data.clips.push(clip);
        }
    }
    let clip_map: HashMap<i64, Clip> = data.clips.iter().map(|c| (c.id, c.clone())).collect();

    {
        let mut stmt = conn.prepare(
            "SELECT id, name, description, is_done, done_snapshot, notes_done_snapshot, created_at \
             FROM projects ORDER BY datetime(created_at) DESC, id DESC",
        )?;
        data.projects = stmt
            .query_map([], |r| {
                Ok(Project {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    description: r.get(2)?,
                    is_done: r.get::<_, i64>(3)? != 0,
                    done_snapshot: r.get(4)?,
                    notes_done_snapshot: r.get(5)?,
                    created_at: r.get::<_, Option<String>>(6)?.unwrap_or_default(),
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
    }

    let mut task_notes: HashMap<i64, Vec<i64>> = HashMap::new();
    {
        let mut stmt = conn.prepare("SELECT task_id, note_id FROM task_notes ORDER BY note_id")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?;
        for row in rows {
            let (tid, nid) = row?;
            task_notes.entry(tid).or_default().push(nid);
        }
    }
    let mut projects_by_task: HashMap<i64, Vec<i64>> = HashMap::new();
    {
        let mut stmt = conn.prepare("SELECT task_id, project_id FROM project_tasks ORDER BY project_id")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?;
        for row in rows {
            let (tid, pid) = row?;
            projects_by_task.entry(tid).or_default().push(pid);
        }
    }
    {
        let mut stmt = conn.prepare(
            "SELECT id, title, is_done, clip_id, created_at, due_date, priority, completed_at, project_id \
             FROM tasks ORDER BY is_done ASC, datetime(created_at) DESC, id DESC",
        )?;
        data.tasks = stmt
            .query_map([], |r| {
                let id: i64 = r.get(0)?;
                let clip_id: Option<i64> = r.get(3)?;
                Ok(Task {
                    id,
                    title: r.get(1)?,
                    is_done: r.get::<_, i64>(2)? != 0,
                    clip_id,
                    created_at: r.get::<_, Option<String>>(4)?.unwrap_or_default(),
                    due_date: r.get(5)?,
                    priority: r.get(6)?,
                    completed_at: r.get(7)?,
                    project_id: r.get(8)?,
                    project_ids: projects_by_task.remove(&id).unwrap_or_default(),
                    clip: clip_id.and_then(|cid| clip_map.get(&cid).cloned()),
                    note_ids: task_notes.remove(&id).unwrap_or_default(),
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
    }

    let mut clips_by_note: HashMap<i64, Vec<i64>> = HashMap::new();
    {
        let mut stmt = conn.prepare("SELECT note_id, clip_id FROM note_clips ORDER BY clip_id")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?;
        for row in rows {
            let (nid, cid) = row?;
            clips_by_note.entry(nid).or_default().push(cid);
        }
    }
    let mut projects_by_note: HashMap<i64, Vec<i64>> = HashMap::new();
    {
        let mut stmt = conn.prepare("SELECT note_id, project_id FROM project_notes ORDER BY project_id")?;
        let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))?;
        for row in rows {
            let (nid, pid) = row?;
            projects_by_note.entry(nid).or_default().push(pid);
        }
    }
    {
        let mut stmt = conn.prepare(
            "SELECT id, title, body, created_at, updated_at, task_id, project_id, is_done, completed_at \
             FROM notes ORDER BY is_done ASC, datetime(updated_at) DESC, id DESC",
        )?;
        data.notes = stmt
            .query_map([], |r| {
                let id: i64 = r.get(0)?;
                let clip_ids = clips_by_note.remove(&id).unwrap_or_default();
                Ok(Note {
                    id,
                    title: r.get(1)?,
                    body: r.get(2)?,
                    created_at: r.get::<_, Option<String>>(3)?.unwrap_or_default(),
                    updated_at: r.get::<_, Option<String>>(4)?.unwrap_or_default(),
                    task_id: r.get(5)?,
                    project_id: r.get(6)?,
                    project_ids: projects_by_note.remove(&id).unwrap_or_default(),
                    is_done: r.get::<_, i64>(7)? != 0,
                    completed_at: r.get(8)?,
                    clips: clip_ids.iter().filter_map(|cid| clip_map.get(cid).cloned()).collect(),
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
    }

    data.settings = load_settings(conn);

    // Profile summary.
    let username = data.settings.get("profile_username").cloned().filter(|s| !s.is_empty()).unwrap_or_else(|| "ユーザー".into());
    let first_used_at = data.settings.get("profile_first_used_at").cloned().filter(|s| !s.is_empty());
    let total_saved = data
        .settings
        .get("stats_total_saved")
        .and_then(|s| s.parse::<i64>().ok())
        .unwrap_or(0);
    let week_saved = conn
        .query_row(
            "SELECT COUNT(*) FROM clips WHERE datetime(created_at) >= datetime('now', '-7 days')",
            [],
            |r| r.get::<_, i64>(0),
        )
        .unwrap_or(0);
    let days_used = if let Some(ref first) = first_used_at {
        conn.query_row(
            "SELECT MAX(1, CAST(julianday('now') - julianday(?) + 1 AS INTEGER))",
            params![first],
            |r| r.get::<_, i64>(0),
        )
        .unwrap_or(1)
    } else {
        1
    };
    let mut picks = Vec::new();
    if let Ok(mut stmt) = conn.prepare("SELECT clip_id FROM profile_picks ORDER BY position, clip_id") {
        if let Ok(rows) = stmt.query_map([], |r| r.get::<_, i64>(0)) {
            picks = rows.flatten().collect();
        }
    }
    data.profile = ProfileData { username, first_used_at, total_saved, week_saved, days_used, picks };

    Ok(data)
}

pub fn toggle_favorite(conn: &Connection, clip_id: i64) -> rusqlite::Result<bool> {
    conn.execute(
        "UPDATE clips SET is_favorite = CASE WHEN is_favorite = 0 THEN 1 ELSE 0 END WHERE id = ?",
        params![clip_id],
    )?;
    let value: i64 = conn.query_row("SELECT is_favorite FROM clips WHERE id = ?", params![clip_id], |r| r.get(0))?;
    Ok(value != 0)
}

fn with_savepoint<T, F>(conn: &Connection, name: &str, f: F) -> rusqlite::Result<T>
where
    F: FnOnce() -> rusqlite::Result<T>,
{
    conn.execute_batch(&format!("SAVEPOINT {name}"))?;
    match f() {
        Ok(v) => {
            conn.execute_batch(&format!("RELEASE {name}"))?;
            Ok(v)
        }
        Err(e) => {
            let _ = conn.execute_batch(&format!("ROLLBACK TO {name}; RELEASE {name}"));
            Err(e)
        }
    }
}

fn table_exists(conn: &Connection, name: &str) -> bool {
    conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?",
        params![name],
        |r| r.get::<_, i64>(0),
    )
    .map(|n| n > 0)
    .unwrap_or(false)
}

pub fn delete_clip(conn: &Connection, clip_id: i64) -> rusqlite::Result<()> {
    with_savepoint(conn, "sp_delete_clip", || {
        // Clear referencing rows explicitly. Legacy databases carry triggers
        // (`INSERT OR REPLACE INTO search_index_meta`) that fail when fired as
        // an ON DELETE SET NULL foreign-key action, so do the updates/deletes
        // as top-level statements inside this savepoint instead.
        conn.execute("UPDATE tasks SET clip_id = NULL WHERE clip_id = ?", params![clip_id])?;
        conn.execute("DELETE FROM note_clips WHERE clip_id = ?", params![clip_id])?;
        conn.execute("DELETE FROM project_clips WHERE clip_id = ?", params![clip_id])?;
        conn.execute("DELETE FROM clip_tags WHERE clip_id = ?", params![clip_id])?;
        conn.execute("DELETE FROM profile_picks WHERE clip_id = ?", params![clip_id])?;
        conn.execute("DELETE FROM clips WHERE id = ?", params![clip_id])?;
        prune_unused_tags(conn)?;
        Ok(())
    })
}

pub fn delete_note(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    with_savepoint(conn, "sp_delete_note", || {
        conn.execute("DELETE FROM note_clips WHERE note_id = ?", params![id])?;
        conn.execute("DELETE FROM project_notes WHERE note_id = ?", params![id])?;
        conn.execute("DELETE FROM task_notes WHERE note_id = ?", params![id])?;
        conn.execute("DELETE FROM notes WHERE id = ?", params![id])?;
        Ok(())
    })
}

pub fn delete_task(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    with_savepoint(conn, "sp_delete_task", || {
        conn.execute("UPDATE notes SET task_id = NULL WHERE task_id = ?", params![id])?;
        conn.execute("DELETE FROM task_notes WHERE task_id = ?", params![id])?;
        conn.execute("DELETE FROM project_tasks WHERE task_id = ?", params![id])?;
        conn.execute("DELETE FROM tasks WHERE id = ?", params![id])?;
        Ok(())
    })
}

pub fn delete_project(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    with_savepoint(conn, "sp_delete_project", || {
        // See delete_clip: perform the ON DELETE SET NULL updates of legacy
        // `project_id` columns ourselves before removing the project row.
        conn.execute("UPDATE clips SET project_id = NULL WHERE project_id = ?", params![id])?;
        conn.execute("UPDATE tasks SET project_id = NULL WHERE project_id = ?", params![id])?;
        conn.execute("UPDATE notes SET project_id = NULL WHERE project_id = ?", params![id])?;
        conn.execute("DELETE FROM project_clips WHERE project_id = ?", params![id])?;
        conn.execute("DELETE FROM project_tasks WHERE project_id = ?", params![id])?;
        conn.execute("DELETE FROM project_notes WHERE project_id = ?", params![id])?;
        if table_exists(conn, "project_assistant_messages") {
            conn.execute("DELETE FROM project_assistant_messages WHERE project_id = ?", params![id])?;
        }
        if table_exists(conn, "project_assistant_action_proposals") {
            conn.execute("DELETE FROM project_assistant_action_proposals WHERE project_id = ?", params![id])?;
        }
        conn.execute("DELETE FROM projects WHERE id = ?", params![id])?;
        Ok(())
    })
}

pub fn delete_category(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    with_savepoint(conn, "sp_delete_category", || {
        conn.execute("UPDATE clips SET category_id = NULL WHERE category_id = ?", params![id])?;
        conn.execute("DELETE FROM categories WHERE id = ?", params![id])?;
        Ok(())
    })
}

pub fn delete_tag(conn: &Connection, id: i64) -> rusqlite::Result<()> {
    with_savepoint(conn, "sp_delete_tag", || {
        conn.execute("DELETE FROM clip_tags WHERE tag_id = ?", params![id])?;
        conn.execute("DELETE FROM tags WHERE id = ?", params![id])?;
        Ok(())
    })
}

pub fn create_task(conn: &Connection, title: &str, project_id: Option<i64>) -> rusqlite::Result<i64> {
    conn.execute(
        "INSERT INTO tasks(title, project_id) VALUES (?, ?)",
        params![title, project_id],
    )?;
    let id = conn.last_insert_rowid();
    if let Some(pid) = project_id {
        conn.execute("INSERT OR IGNORE INTO project_tasks(project_id, task_id) VALUES (?, ?)", params![pid, id])?;
    }
    Ok(id)
}

pub fn update_task(
    conn: &Connection,
    id: i64,
    title: Option<&str>,
    due_date: Option<&str>,
    priority: Option<i64>,
    is_done: Option<bool>,
) -> rusqlite::Result<()> {
    if let Some(t) = title {
        conn.execute("UPDATE tasks SET title = ? WHERE id = ?", params![t, id])?;
    }
    if let Some(d) = due_date {
        let v = if d.trim().is_empty() { None } else { Some(d.trim()) };
        conn.execute("UPDATE tasks SET due_date = ? WHERE id = ?", params![v, id])?;
    }
    if let Some(p) = priority {
        let v = if p <= 0 { None } else { Some(p) };
        conn.execute("UPDATE tasks SET priority = ? WHERE id = ?", params![v, id])?;
    }
    if let Some(done) = is_done {
        if done {
            conn.execute(
                "UPDATE tasks SET is_done = 1, completed_at = COALESCE(completed_at, datetime('now')) WHERE id = ?",
                params![id],
            )?;
        } else {
            conn.execute("UPDATE tasks SET is_done = 0, completed_at = NULL WHERE id = ?", params![id])?;
        }
    }
    Ok(())
}

pub fn toggle_task(conn: &Connection, id: i64) -> rusqlite::Result<bool> {
    conn.execute(
        "UPDATE tasks SET is_done = CASE WHEN is_done = 0 THEN 1 ELSE 0 END, \
         completed_at = CASE WHEN is_done = 0 THEN datetime('now') ELSE NULL END WHERE id = ?",
        params![id],
    )?;
    let done: i64 = conn.query_row("SELECT is_done FROM tasks WHERE id = ?", params![id], |r| r.get(0))?;
    Ok(done != 0)
}

pub fn create_note(conn: &Connection, title: &str, body: &str, project_id: Option<i64>) -> rusqlite::Result<i64> {
    let title = if title.trim().is_empty() { "無題のメモ" } else { title.trim() };
    conn.execute(
        "INSERT INTO notes(title, body, project_id, updated_at) VALUES (?, ?, ?, datetime('now'))",
        params![title, body, project_id],
    )?;
    let id = conn.last_insert_rowid();
    if let Some(pid) = project_id {
        conn.execute("INSERT OR IGNORE INTO project_notes(project_id, note_id) VALUES (?, ?)", params![pid, id])?;
    }
    Ok(id)
}

pub fn update_note(conn: &Connection, id: i64, title: Option<&str>, body: Option<&str>, is_done: Option<bool>) -> rusqlite::Result<()> {
    if let Some(t) = title {
        conn.execute("UPDATE notes SET title = ?, updated_at = datetime('now') WHERE id = ?", params![t, id])?;
    }
    if let Some(b) = body {
        conn.execute("UPDATE notes SET body = ?, updated_at = datetime('now') WHERE id = ?", params![b, id])?;
    }
    if let Some(done) = is_done {
        if done {
            conn.execute(
                "UPDATE notes SET is_done = 1, completed_at = COALESCE(completed_at, datetime('now')), updated_at = datetime('now') WHERE id = ?",
                params![id],
            )?;
        } else {
            conn.execute(
                "UPDATE notes SET is_done = 0, completed_at = NULL, updated_at = datetime('now') WHERE id = ?",
                params![id],
            )?;
        }
    }
    Ok(())
}

pub fn toggle_note(conn: &Connection, id: i64) -> rusqlite::Result<bool> {
    conn.execute(
        "UPDATE notes SET is_done = CASE WHEN is_done = 0 THEN 1 ELSE 0 END, \
         completed_at = CASE WHEN is_done = 0 THEN datetime('now') ELSE NULL END, updated_at = datetime('now') WHERE id = ?",
        params![id],
    )?;
    let done: i64 = conn.query_row("SELECT is_done FROM notes WHERE id = ?", params![id], |r| r.get(0))?;
    Ok(done != 0)
}

pub fn create_project(conn: &Connection, name: &str, description: Option<&str>) -> rusqlite::Result<i64> {
    conn.execute("INSERT INTO projects(name, description) VALUES (?, ?)", params![name, description])?;
    Ok(conn.last_insert_rowid())
}

pub fn update_project(conn: &Connection, id: i64, name: Option<&str>, description: Option<&str>, is_done: Option<bool>) -> rusqlite::Result<()> {
    if let Some(n) = name {
        conn.execute("UPDATE projects SET name = ? WHERE id = ?", params![n, id])?;
    }
    if let Some(d) = description {
        let v = if d.trim().is_empty() { None } else { Some(d.trim()) };
        conn.execute("UPDATE projects SET description = ? WHERE id = ?", params![v, id])?;
    }
    if let Some(done) = is_done {
        conn.execute("UPDATE projects SET is_done = ? WHERE id = ?", params![if done { 1 } else { 0 }, id])?;
    }
    Ok(())
}

pub fn duplicate_project(conn: &Connection, id: i64) -> rusqlite::Result<Option<i64>> {
    let mut stmt = conn.prepare("SELECT name, description, is_done FROM projects WHERE id = ?")?;
    let row = stmt.query_row(params![id], |r| {
        Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, i64>(2)?))
    });
    let Ok((name, desc, done)) = row else { return Ok(None) };
    conn.execute(
        "INSERT INTO projects(name, description, is_done) VALUES (?, ?, ?)",
        params![format!("{name} のコピー"), desc, done],
    )?;
    let new_id = conn.last_insert_rowid();
    conn.execute(
        "INSERT OR IGNORE INTO project_clips(project_id, clip_id) SELECT ?, clip_id FROM project_clips WHERE project_id = ?",
        params![new_id, id],
    )?;
    conn.execute(
        "INSERT OR IGNORE INTO project_tasks(project_id, task_id) SELECT ?, task_id FROM project_tasks WHERE project_id = ?",
        params![new_id, id],
    )?;
    conn.execute(
        "INSERT OR IGNORE INTO project_notes(project_id, note_id) SELECT ?, note_id FROM project_notes WHERE project_id = ?",
        params![new_id, id],
    )?;
    Ok(Some(new_id))
}

pub fn set_project_link(conn: &Connection, table: &str, project_id: i64, item_id: i64, linked: bool) -> rusqlite::Result<()> {
    let (id_col, other_col) = match table {
        "project_clips" => ("clip_id", "project_id"),
        "project_tasks" => ("task_id", "project_id"),
        "project_notes" => ("note_id", "project_id"),
        _ => return Ok(()),
    };
    if linked {
        conn.execute(
            &format!("INSERT OR IGNORE INTO {table}(project_id, {id_col}) VALUES (?, ?)"),
            params![project_id, item_id],
        )?;
    } else {
        conn.execute(
            &format!("DELETE FROM {table} WHERE {other_col} = ? AND {id_col} = ?"),
            params![project_id, item_id],
        )?;
        // Older rows also carry a primary project_id column; clear it too so
        // unlinking from the project page actually removes the item.
        match table {
            "project_clips" => {
                conn.execute(
                    "UPDATE clips SET project_id = NULL WHERE id = ? AND project_id = ?",
                    params![item_id, project_id],
                )?;
            }
            "project_tasks" => {
                conn.execute(
                    "UPDATE tasks SET project_id = NULL WHERE id = ? AND project_id = ?",
                    params![item_id, project_id],
                )?;
            }
            "project_notes" => {
                conn.execute(
                    "UPDATE notes SET project_id = NULL WHERE id = ? AND project_id = ?",
                    params![item_id, project_id],
                )?;
            }
            _ => {}
        }
    }
    Ok(())
}

pub fn add_pick(conn: &Connection, clip_id: i64) -> rusqlite::Result<()> {
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM profile_picks", [], |r| r.get(0))?;
    if count >= 3 {
        return Ok(());
    }
    let pos: i64 = conn.query_row("SELECT COALESCE(MAX(position) + 1, 0) FROM profile_picks", [], |r| r.get(0))?;
    conn.execute("INSERT OR IGNORE INTO profile_picks(clip_id, position) VALUES (?, ?)", params![clip_id, pos])?;
    Ok(())
}

pub fn remove_pick(conn: &Connection, clip_id: i64) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM profile_picks WHERE clip_id = ?", params![clip_id])?;
    Ok(())
}

pub fn set_profile_name(conn: &Connection, name: &str) -> rusqlite::Result<()> {
    set_setting(conn, "profile_username", name.trim())?;
    Ok(())
}

pub fn ensure_first_used(conn: &Connection) -> rusqlite::Result<()> {
    let exists: Option<String> = conn
        .query_row("SELECT value FROM settings WHERE key = 'profile_first_used_at'", [], |r| r.get(0))
        .optional()?;
    if exists.is_none() {
        let now: String = conn.query_row("SELECT datetime('now','localtime')", [], |r| r.get(0))?;
        set_setting(conn, "profile_first_used_at", &now)?;
    }
    Ok(())
}

/// External web access and project-scoped AI were removed from the UI and are
/// always disabled in the native app (enforced on every startup).
pub fn reset_legacy_remote_access_once(conn: &Connection) -> rusqlite::Result<()> {
    if get_setting_str(conn, "remote_access_enabled", "false") != "false" {
        set_setting(conn, "remote_access_enabled", "false")?;
    }
    if get_setting_str(conn, "project_assistant_enabled", "false") != "false" {
        set_setting(conn, "project_assistant_enabled", "false")?;
    }
    let marker: Option<String> = conn
        .query_row("SELECT value FROM settings WHERE key = 'legacy_remote_reset_v1'", [], |r| r.get(0))
        .optional()?;
    if marker.is_none() {
        set_setting(conn, "legacy_remote_reset_v1", "1")?;
    }
    Ok(())
}

fn copy_dir_recursive(src: &std::path::Path, dst: &std::path::Path, depth: u32) {
    if depth > 24 || std::fs::create_dir_all(dst).is_err() {
        return;
    }
    let Ok(entries) = std::fs::read_dir(src) else { return };
    for entry in entries.flatten() {
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_dir_recursive(&from, &to, depth + 1);
        } else {
            let _ = std::fs::copy(&from, &to);
        }
    }
}

fn dir_size(path: &std::path::Path) -> i64 {
    let mut total = 0i64;
    if let Ok(entries) = std::fs::read_dir(path) {
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                total += dir_size(&p);
            } else if let Ok(m) = p.metadata() {
                total += m.len() as i64;
            }
        }
    }
    total
}

/// Import a dropped local file or folder as a `local` clip. Honors the
/// `file_save_method` setting (`copy` copies into uploads/local, `reference`
/// links to the original path). Returns the new clip id.
pub fn import_local_path(conn: &Connection, source: &std::path::Path) -> rusqlite::Result<Option<i64>> {
    if !source.exists() {
        return Ok(None);
    }
    let name = source
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "unnamed".into());
    let is_folder = source.is_dir();
    let copy_mode = get_setting_str(conn, "file_save_method", "reference") == "copy";
    let (url, file_ref, file_size): (String, String, Option<i64>) = if copy_mode {
        let dir = crate::paths::local_files_dir();
        let _ = std::fs::create_dir_all(&dir);
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let ext = if is_folder {
            String::new()
        } else {
            source
                .extension()
                .map(|e| format!(".{}", e.to_string_lossy()))
                .unwrap_or_default()
        };
        let key = format!("{}:{}:{stamp}", source.display(), std::process::id());
        let stored = format!("{}{}", &crate::paths::sha256_hex(key.as_bytes())[..16], ext);
        let dest = dir.join(&stored);
        if is_folder {
            copy_dir_recursive(source, &dest, 0);
            (format!("local://copy/{stored}"), "copy".to_string(), Some(dir_size(&dest)))
        } else {
            let _ = std::fs::copy(source, &dest);
            let size = std::fs::metadata(source).ok().map(|m| m.len() as i64);
            (format!("local://copy/{stored}"), "copy".to_string(), size)
        }
    } else {
        let size = std::fs::metadata(source).ok().map(|m| m.len() as i64);
        (source.to_string_lossy().to_string(), "reference".to_string(), size)
    };
    conn.execute(
        "INSERT INTO clips(url, title, thumbnail_url, clip_type, file_ref, file_size, is_folder) \
         VALUES (?, ?, NULL, 'local', ?, ?, ?)",
        params![url, name, file_ref, file_size, if is_folder { 1 } else { 0 }],
    )?;
    let id = conn.last_insert_rowid();
    let _ = increment_total_saved(conn);
    Ok(Some(id))
}

pub fn increment_total_saved(conn: &Connection) -> rusqlite::Result<()> {
    add_asset_stat(conn, "stats_total_saved")
}

fn resolve_category(conn: &Connection, name: Option<&str>) -> rusqlite::Result<Option<i64>> {
    let Some(name) = name.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    conn.execute("INSERT OR IGNORE INTO categories(name) VALUES (?)", params![name])?;
    conn.query_row("SELECT id FROM categories WHERE name = ?", params![name], |r| r.get(0)).map(Some)
}

fn resolve_tag_ids(conn: &Connection, names: &[String]) -> rusqlite::Result<Vec<i64>> {
    let mut ids = Vec::new();
    for raw in names {
        let name = raw.trim();
        if name.is_empty() {
            continue;
        }
        conn.execute("INSERT OR IGNORE INTO tags(name) VALUES (?)", params![name])?;
        let id: i64 = conn.query_row("SELECT id FROM tags WHERE name = ?", params![name], |r| r.get(0))?;
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    Ok(ids)
}

pub struct ClipUpdate {
    pub title: Option<String>,
    pub comment: Option<String>,
    pub category: Option<String>,
    pub tags: Option<Vec<String>>,
    pub thumbnail_url: Option<String>,
    pub project_ids: Option<Vec<i64>>,
}

pub fn update_clip(conn: &Connection, clip_id: i64, update: &ClipUpdate) -> rusqlite::Result<()> {
    if let Some(title) = &update.title {
        conn.execute("UPDATE clips SET title = ? WHERE id = ?", params![title, clip_id])?;
    }
    if let Some(comment) = &update.comment {
        conn.execute("UPDATE clips SET comment = ? WHERE id = ?", params![comment, clip_id])?;
    }
    if let Some(thumb) = &update.thumbnail_url {
        conn.execute("UPDATE clips SET thumbnail_url = ? WHERE id = ?", params![thumb, clip_id])?;
    }
    if let Some(category) = &update.category {
        let cid = resolve_category(conn, Some(category))?;
        conn.execute("UPDATE clips SET category_id = ? WHERE id = ?", params![cid, clip_id])?;
    }
    if let Some(tags) = &update.tags {
        let tag_ids = resolve_tag_ids(conn, tags)?;
        conn.execute("DELETE FROM clip_tags WHERE clip_id = ?", params![clip_id])?;
        for tid in tag_ids {
            conn.execute("INSERT OR IGNORE INTO clip_tags(clip_id, tag_id) VALUES (?, ?)", params![clip_id, tid])?;
        }
        prune_unused_tags(conn)?;
    }
    if let Some(project_ids) = &update.project_ids {
        conn.execute("DELETE FROM project_clips WHERE clip_id = ?", params![clip_id])?;
        for pid in project_ids {
            conn.execute("INSERT OR IGNORE INTO project_clips(project_id, clip_id) VALUES (?, ?)", params![pid, clip_id])?;
        }
        let first = project_ids.first().copied();
        conn.execute("UPDATE clips SET project_id = ? WHERE id = ?", params![first, clip_id])?;
    }
    Ok(())
}

pub fn add_asset_stat(conn: &Connection, key: &str) -> rusqlite::Result<()> {
    let current: i64 = conn
        .query_row("SELECT value FROM settings WHERE key = ?", params![key], |r| r.get::<_, Option<String>>(0))
        .optional()?
        .flatten()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    set_setting(conn, key, &(current + 1).to_string())
}


#[cfg(test)]
mod tests {
    use super::*;

    fn mem() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        init_db(&conn).unwrap();
        conn
    }

    fn table_exists(conn: &Connection, name: &str) -> bool {
        let n: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type IN ('table','view') AND name = ?",
                params![name],
                |r| r.get(0),
            )
            .unwrap();
        n == 1
    }

    #[test]
    fn init_db_creates_schema_and_is_idempotent() {
        let conn = mem();
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(version, 1);
        for table in [
            "clips", "categories", "tags", "clip_tags", "projects", "notes", "tasks", "settings",
            "project_clips", "project_notes", "project_tasks", "note_clips", "task_notes", "profile_picks",
        ] {
            assert!(table_exists(&conn, table), "missing table {table}");
        }
        let clip_id = {
            conn.execute("INSERT INTO clips(url, title) VALUES ('https://example.com', 'one')", []).unwrap();
            conn.last_insert_rowid()
        };
        init_db(&conn).unwrap();
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM clips WHERE id = ?", params![clip_id], |r| r.get(0)).unwrap();
        assert_eq!(count, 1, "re-running init_db must not touch existing rows");
    }

    #[test]
    fn notes_tasks_projects_crud_and_duplicate() {
        let conn = mem();
        let pid = create_project(&conn, "Video", Some("desc")).unwrap();
        let nid = create_note(&conn, "  ", "body", Some(pid)).unwrap();
        let tid = create_task(&conn, "Task A", Some(pid)).unwrap();

        // Note title fallback + project link through project_notes.
        let title: String = conn.query_row("SELECT title FROM notes WHERE id = ?", params![nid], |r| r.get(0)).unwrap();
        assert_eq!(title, "無題のメモ");
        let linked: i64 = conn.query_row("SELECT COUNT(*) FROM project_notes WHERE project_id = ? AND note_id = ?", params![pid, nid], |r| r.get(0)).unwrap();
        assert_eq!(linked, 1);

        // Task toggle stores completed_at; update_task sets priority/due.
        assert!(toggle_task(&conn, tid).unwrap());
        let done: (i64, Option<String>) = conn
            .query_row("SELECT is_done, completed_at FROM tasks WHERE id = ?", params![tid], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert_eq!(done.0, 1);
        assert!(done.1.is_some());
        update_task(&conn, tid, None, Some("2026-01-02"), Some(3), None).unwrap();
        let (due, prio): (Option<String>, Option<i64>) = conn
            .query_row("SELECT due_date, priority FROM tasks WHERE id = ?", params![tid], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert_eq!(due.as_deref(), Some("2026-01-02"));
        assert_eq!(prio, Some(3));

        // Duplicating a project copies its links but not the originals.
        let copy = duplicate_project(&conn, pid).unwrap().unwrap();
        let name: String = conn.query_row("SELECT name FROM projects WHERE id = ?", params![copy], |r| r.get(0)).unwrap();
        assert_eq!(name, "Video のコピー");
        let copied_notes: i64 = conn.query_row("SELECT COUNT(*) FROM project_notes WHERE project_id = ?", params![copy], |r| r.get(0)).unwrap();
        let copied_tasks: i64 = conn.query_row("SELECT COUNT(*) FROM project_tasks WHERE project_id = ?", params![copy], |r| r.get(0)).unwrap();
        assert_eq!((copied_notes, copied_tasks), (1, 1));

        // Unlinking removes only the link.
        set_project_link(&conn, "project_tasks", pid, tid, false).unwrap();
        let orig_tasks: i64 = conn.query_row("SELECT COUNT(*) FROM project_tasks WHERE project_id = ?", params![pid], |r| r.get(0)).unwrap();
        assert_eq!(orig_tasks, 0);
        let task_still_there: i64 = conn.query_row("SELECT COUNT(*) FROM tasks WHERE id = ?", params![tid], |r| r.get(0)).unwrap();
        assert_eq!(task_still_there, 1);
    }

    #[test]
    fn clip_update_resolves_category_tags_and_projects() {
        let conn = mem();
        conn.execute("INSERT INTO clips(url, title) VALUES ('https://example.com/a', 'A')", []).unwrap();
        let cid = conn.last_insert_rowid();
        let pid = create_project(&conn, "P", None).unwrap();
        let update = ClipUpdate {
            title: Some("New title".into()),
            comment: Some("comment".into()),
            category: Some("Design".into()),
            tags: Some(vec!["one".into(), "two".into(), "one".into()]),
            thumbnail_url: None,
            project_ids: Some(vec![pid]),
        };
        update_clip(&conn, cid, &update).unwrap();
        let data = load_all(&conn).unwrap();
        let clip = data.clips.iter().find(|c| c.id == cid).unwrap();
        assert_eq!(clip.title.as_deref(), Some("New title"));
        assert_eq!(clip.category.as_deref(), Some("Design"));
        let mut tags: Vec<&str> = clip.tags.iter().map(|t| t.name.as_str()).collect();
        tags.sort();
        assert_eq!(tags, vec!["one", "two"]);
        assert_eq!(clip.project_ids, vec![pid]);
        let cat_id = clip.category_id.unwrap();

        // Deleting a category clears clips.category_id but keeps the clip.
        delete_category(&conn, cat_id).unwrap();
        let cat: Option<i64> = conn.query_row("SELECT category_id FROM clips WHERE id = ?", params![cid], |r| r.get(0)).unwrap();
        assert_eq!(cat, None);
    }

    #[test]
    fn favorite_picks_and_profile_name() {
        let conn = mem();
        for i in 0..4 {
            conn.execute("INSERT INTO clips(url, title) VALUES (?, ?)", params![format!("https://example.com/{i}"), format!("c{i}")]).unwrap();
        }
        assert!(toggle_favorite(&conn, 1).unwrap());
        assert!(!toggle_favorite(&conn, 1).unwrap());

        add_pick(&conn, 1).unwrap();
        add_pick(&conn, 2).unwrap();
        add_pick(&conn, 3).unwrap();
        add_pick(&conn, 4).unwrap(); // capped at 3
        let picks: i64 = conn.query_row("SELECT COUNT(*) FROM profile_picks", [], |r| r.get(0)).unwrap();
        assert_eq!(picks, 3);
        remove_pick(&conn, 2).unwrap();
        let picks: i64 = conn.query_row("SELECT COUNT(*) FROM profile_picks", [], |r| r.get(0)).unwrap();
        assert_eq!(picks, 2);

        set_profile_name(&conn, "  tester ").unwrap();
        ensure_first_used(&conn).unwrap();
        let data = load_all(&conn).unwrap();
        assert_eq!(data.profile.username, "tester");
        assert!(data.profile.first_used_at.is_some());
    }

    #[test]
    fn remote_access_and_project_assistant_are_always_disabled() {
        let conn = mem();
        set_setting(&conn, "remote_access_enabled", "true").unwrap();
        set_setting(&conn, "project_assistant_enabled", "true").unwrap();
        reset_legacy_remote_access_once(&conn).unwrap();
        assert_eq!(get_setting_str(&conn, "remote_access_enabled", "true"), "false");
        assert_eq!(get_setting_str(&conn, "project_assistant_enabled", "true"), "false");
        // Re-enabling a removed setting must be undone on the next startup too.
        set_setting(&conn, "remote_access_enabled", "true").unwrap();
        set_setting(&conn, "project_assistant_enabled", "true").unwrap();
        reset_legacy_remote_access_once(&conn).unwrap();
        assert_eq!(get_setting_str(&conn, "remote_access_enabled", "true"), "false");
        assert_eq!(get_setting_str(&conn, "project_assistant_enabled", "true"), "false");
    }

    #[test]
    fn unused_tags_are_pruned_automatically() {
        let conn = mem();
        conn.execute("INSERT INTO clips(url, title) VALUES ('https://example.com/a', 'A')", []).unwrap();
        let c1 = conn.last_insert_rowid();
        conn.execute("INSERT INTO clips(url, title) VALUES ('https://example.com/b', 'B')", []).unwrap();
        let c2 = conn.last_insert_rowid();
        let upd = |tags: &[&str]| ClipUpdate {
            title: None,
            comment: None,
            category: None,
            tags: Some(tags.iter().map(|s| s.to_string()).collect()),
            thumbnail_url: None,
            project_ids: None,
        };
        let tag_names = |conn: &Connection| -> Vec<String> {
            let mut stmt = conn.prepare("SELECT name FROM tags ORDER BY name").unwrap();
            let rows = stmt.query_map([], |r| r.get::<_, String>(0)).unwrap();
            rows.flatten().collect()
        };
        update_clip(&conn, c1, &upd(&["alpha", "beta"])).unwrap();
        update_clip(&conn, c2, &upd(&["beta"])).unwrap();
        assert_eq!(tag_names(&conn), vec!["alpha", "beta"]);
        // Removing a tag from its last clip deletes the tag row.
        update_clip(&conn, c1, &upd(&["gamma"])).unwrap();
        assert_eq!(tag_names(&conn), vec!["beta", "gamma"]);
        // Deleting the last clip using a tag deletes the tag row.
        delete_clip(&conn, c2).unwrap();
        assert_eq!(tag_names(&conn), vec!["gamma"]);
        update_clip(&conn, c1, &upd(&[])).unwrap();
        assert!(tag_names(&conn).is_empty());
    }

    #[test]
    fn delete_project_and_links_work_with_legacy_search_triggers() {
        let conn = mem();
        // Recreate the legacy search index triggers whose INSERT OR REPLACE
        // statement fails when SQLite runs it inside an FK action.
        conn.execute_batch(
            "CREATE TABLE search_index_meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);\
             INSERT INTO search_index_meta(key, value) VALUES ('dirty', '1');\
             CREATE TRIGGER search_dirty_clips_update AFTER UPDATE ON clips BEGIN \
               INSERT OR REPLACE INTO search_index_meta(key, value) VALUES ('dirty', '1'); END;\
             CREATE TRIGGER search_dirty_project_clips_delete AFTER DELETE ON project_clips BEGIN \
               INSERT OR REPLACE INTO search_index_meta(key, value) VALUES ('dirty', '1'); END;\
             CREATE TRIGGER search_dirty_projects_delete AFTER DELETE ON projects BEGIN \
               INSERT OR REPLACE INTO search_index_meta(key, value) VALUES ('dirty', '1'); END;",
        )
        .unwrap();
        let pid = create_project(&conn, "Delete Me", None).unwrap();
        let keep_pid = create_project(&conn, "Keep", None).unwrap();
        conn.execute(
            "INSERT INTO clips(url, title, project_id) VALUES ('https://example.com/x', 'X', ?)",
            params![pid],
        )
        .unwrap();
        let cid = conn.last_insert_rowid();
        conn.execute("INSERT INTO project_clips(project_id, clip_id) VALUES (?, ?)", params![pid, cid]).unwrap();
        conn.execute("INSERT INTO project_clips(project_id, clip_id) VALUES (?, ?)", params![keep_pid, cid]).unwrap();
        let tid = create_task(&conn, "Task", Some(pid)).unwrap();
        let nid = create_note(&conn, "Note", "body", Some(pid)).unwrap();
        conn.execute("INSERT INTO profile_picks(clip_id, position) VALUES (?, 0)", params![cid]).unwrap();

        delete_project(&conn, pid).unwrap();
        let projects_left: i64 = conn.query_row("SELECT COUNT(*) FROM projects WHERE id = ?", params![pid], |r| r.get(0)).unwrap();
        assert_eq!(projects_left, 0);
        // Linked items survive, legacy project_id columns are cleared.
        for (table, col, id) in [("clips", "project_id", cid), ("tasks", "project_id", tid), ("notes", "project_id", nid)] {
            let v: Option<i64> = conn
                .query_row(&format!("SELECT {col} FROM {table} WHERE id = ?"), params![id], |r| r.get(0))
                .unwrap();
            assert_eq!(v, None, "{table}.project_id should be cleared");
        }
        let join_left: i64 = conn.query_row("SELECT COUNT(*) FROM project_clips WHERE project_id = ?", params![pid], |r| r.get(0)).unwrap();
        assert_eq!(join_left, 0);
        let keep_link: i64 = conn.query_row("SELECT COUNT(*) FROM project_clips WHERE project_id = ?", params![keep_pid], |r| r.get(0)).unwrap();
        assert_eq!(keep_link, 1);

        // Deleting a clip also clears task.clip_id and dependent rows cleanly.
        conn.execute("UPDATE tasks SET clip_id = ? WHERE id = ?", params![cid, tid]).unwrap();
        delete_clip(&conn, cid).unwrap();
        let clip_left: i64 = conn.query_row("SELECT COUNT(*) FROM clips WHERE id = ?", params![cid], |r| r.get(0)).unwrap();
        assert_eq!(clip_left, 0);
        let clip_link: Option<i64> = conn.query_row("SELECT clip_id FROM tasks WHERE id = ?", params![tid], |r| r.get(0)).unwrap();
        assert_eq!(clip_link, None);
        let picks_left: i64 = conn.query_row("SELECT COUNT(*) FROM profile_picks WHERE clip_id = ?", params![cid], |r| r.get(0)).unwrap();
        assert_eq!(picks_left, 0);
    }

    #[test]
    fn dedupe_clips_keeps_newest_and_prunes_tags() {
        let conn = mem();
        conn.execute("INSERT INTO clips(url, title) VALUES ('https://example.com/dup', 'old')", []).unwrap();
        let old_id = conn.last_insert_rowid();
        conn.execute("INSERT INTO clips(url, title) VALUES ('https://example.com/dup', 'new')", []).unwrap();
        let new_id = conn.last_insert_rowid();
        let upd = ClipUpdate {
            title: None,
            comment: None,
            category: None,
            tags: Some(vec!["orphan".into()]),
            thumbnail_url: None,
            project_ids: None,
        };
        update_clip(&conn, old_id, &upd).unwrap();
        let removed = dedupe_clips(&conn).unwrap();
        assert_eq!(removed, 1);
        let (left_id, tags_left): (i64, i64) = conn
            .query_row("SELECT (SELECT id FROM clips WHERE url = 'https://example.com/dup'), (SELECT COUNT(*) FROM tags)", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert_eq!(left_id, new_id);
        assert_eq!(tags_left, 0);
    }

    #[test]
    fn import_local_reference_mode_marks_local_clip() {
        let conn = mem();
        let dir = std::env::temp_dir().join(format!("sparkle-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("sample image.png");
        std::fs::write(&file, b"not-a-real-png").unwrap();
        let id = import_local_path(&conn, &file).unwrap().unwrap();
        let data = load_all(&conn).unwrap();
        let clip = data.clips.iter().find(|c| c.id == id).unwrap();
        assert!(clip.is_local());
        assert_eq!(clip.title.as_deref(), Some("sample image.png"));
        assert_eq!(clip.url, file.to_string_lossy());
        assert_eq!(clip.file_ref.as_deref(), Some("reference"));
        assert_eq!(clip.thumbnail_source_url().as_deref(), Some(file.to_string_lossy().as_ref()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

pub fn dedupe_clips(conn: &Connection) -> rusqlite::Result<usize> {
    let ids: Vec<i64> = {
        let mut stmt = conn.prepare(
            "SELECT id FROM clips WHERE url IS NOT NULL AND trim(url) != '' \
             AND id NOT IN (SELECT MAX(id) FROM clips WHERE url IS NOT NULL AND trim(url) != '' GROUP BY url)",
        )?;
        let rows = stmt.query_map([], |r| r.get::<_, i64>(0))?;
        rows.collect::<Result<Vec<_>, _>>()?
    };
    let mut removed = 0usize;
    for id in ids {
        delete_clip(conn, id)?;
        removed += 1;
    }
    prune_unused_tags(conn)?;
    Ok(removed)
}

pub fn delete_unused_tags(conn: &Connection) -> rusqlite::Result<usize> {
    conn.execute(
        "DELETE FROM tags WHERE id NOT IN (SELECT DISTINCT tag_id FROM clip_tags)",
        [],
    )
}

fn prune_unused_tags(conn: &Connection) -> rusqlite::Result<()> {
    let _ = delete_unused_tags(conn)?;
    Ok(())
}

pub fn vacuum_db(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch("VACUUM")
}
