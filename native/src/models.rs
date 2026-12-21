use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct TagOut {
    pub id: i64,
    pub name: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Clip {
    pub id: i64,
    pub url: String,
    pub title: Option<String>,
    pub thumbnail_url: Option<String>,
    pub comment: Option<String>,
    pub category_id: Option<i64>,
    pub category: Option<String>,
    pub is_favorite: bool,
    pub created_at: String,
    pub clip_type: Option<String>,
    pub file_ref: Option<String>,
    pub file_size: Option<i64>,
    pub is_folder: bool,
    pub project_id: Option<i64>,
    pub project_ids: Vec<i64>,
    pub tags: Vec<TagOut>,
}

impl Clip {
    pub fn is_local(&self) -> bool {
        self.clip_type.as_deref() == Some("local")
    }
    pub fn display_title(&self) -> &str {
        match self.title.as_deref() {
            Some(t) if !t.trim().is_empty() => t,
            _ => "(無題)",
        }
    }
    /// Resolve a `local://copy/<stored>` or plain-path clip URL to a filesystem path.
    pub fn local_path(&self) -> std::path::PathBuf {
        if let Some(rest) = self.url.strip_prefix("local://") {
            let name = rest.rsplit('/').next().unwrap_or(rest);
            crate::paths::local_files_dir().join(name)
        } else {
            std::path::PathBuf::from(&self.url)
        }
    }
    /// For image local files, prefer serving the source file as a thumbnail when
    /// the DB has no thumbnail_url (keeps the grid visual without extra copies).
    pub fn thumbnail_source_url(&self) -> Option<String> {
        if let Some(t) = self.thumbnail_url.as_deref().filter(|t| !t.trim().is_empty()) {
            return Some(t.to_string());
        }
        if self.is_local() && !self.is_folder {
            let path = self.local_path();
            let ext = path.extension()?.to_str()?.to_ascii_lowercase();
            if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp") && path.is_file() {
                return Some(path.to_string_lossy().to_string());
            }
        }
        None
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Category {
    pub id: i64,
    pub name: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Project {
    pub id: i64,
    pub name: String,
    pub description: Option<String>,
    pub is_done: bool,
    pub created_at: String,
    pub done_snapshot: Option<String>,
    pub notes_done_snapshot: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Note {
    pub id: i64,
    pub title: String,
    pub body: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub task_id: Option<i64>,
    pub project_id: Option<i64>,
    pub project_ids: Vec<i64>,
    pub is_done: bool,
    pub completed_at: Option<String>,
    pub clips: Vec<Clip>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Task {
    pub id: i64,
    pub title: String,
    pub is_done: bool,
    pub clip_id: Option<i64>,
    pub created_at: String,
    pub due_date: Option<String>,
    pub priority: Option<i64>,
    pub completed_at: Option<String>,
    pub project_id: Option<i64>,
    pub project_ids: Vec<i64>,
    pub clip: Option<Clip>,
    pub note_ids: Vec<i64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ProfileData {
    pub username: String,
    pub first_used_at: Option<String>,
    pub total_saved: i64,
    pub week_saved: i64,
    pub days_used: i64,
    pub picks: Vec<i64>,
}

#[derive(Clone, Debug, Default)]
pub struct AppData {
    pub clips: Vec<Clip>,
    pub categories: Vec<Category>,
    pub tags: Vec<TagOut>,
    pub projects: Vec<Project>,
    pub notes: Vec<Note>,
    pub tasks: Vec<Task>,
    pub settings: std::collections::HashMap<String, String>,
    pub profile: ProfileData,
}
