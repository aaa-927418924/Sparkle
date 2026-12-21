use std::path::PathBuf;

pub fn app_data_dir() -> PathBuf {
    if let Ok(appdata) = std::env::var("APPDATA") {
        if !appdata.is_empty() {
            return PathBuf::from(appdata).join("Sparkle");
        }
    }
    home_dir().join(".sparkle")
}

pub fn home_dir() -> PathBuf {
    if let Ok(profile) = std::env::var("USERPROFILE") {
        if !profile.is_empty() {
            return PathBuf::from(profile);
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        if !home.is_empty() {
            return PathBuf::from(home);
        }
    }
    PathBuf::from(".")
}

pub fn db_path() -> PathBuf {
    app_data_dir().join("clips.db")
}

pub fn uploads_dir() -> PathBuf {
    app_data_dir().join("uploads")
}

pub fn thumbnails_dir() -> PathBuf {
    uploads_dir().join("thumbnails")
}

pub fn local_files_dir() -> PathBuf {
    uploads_dir().join("local")
}

pub fn plugins_dir() -> PathBuf {
    app_data_dir().join("plugins")
}

pub fn plugin_data_dir() -> PathBuf {
    app_data_dir().join("plugin-data")
}

pub fn ai_export_dir() -> PathBuf {
    home_dir().join("Documents").join("Sparkle").join("ai-export")
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

pub fn webview_dir() -> PathBuf {
    app_data_dir().join("webview")
}
