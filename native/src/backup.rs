use crate::paths;
use rusqlite::Connection;
use std::path::Path;

fn ps_escape(s: &str) -> String {
    s.replace('\'', "''")
}

fn run_powershell(cmd: &str) -> Result<(), String> {
    let out = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", cmd])
        .output()
        .map_err(|e| format!("PowerShell を起動できません: {e}"))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let out_txt = String::from_utf8_lossy(&out.stdout).trim().to_string();
        return Err(if err.is_empty() { out_txt } else { err });
    }
    Ok(())
}

fn copy_dir(src: &Path, dst: &Path) {
    let _ = std::fs::create_dir_all(dst);
    let Ok(entries) = std::fs::read_dir(src) else { return };
    for entry in entries.flatten() {
        let from = entry.path();
        let to = dst.join(entry.file_name());
        if from.is_dir() {
            copy_dir(&from, &to);
        } else {
            let _ = std::fs::copy(&from, &to);
        }
    }
}

/// Export DB + uploads + plugins + native-state to a ZIP chosen by the user.
pub fn export_backup(conn: &Connection, zip_path: &Path) -> Result<String, String> {
    // Fold any WAL pages back into clips.db so the archived DB is self-contained.
    let _ = conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
    let app = paths::app_data_dir();
    let mut items: Vec<String> = Vec::new();
    for name in ["clips.db", "uploads", "plugins", "native-state.json"] {
        let p = app.join(name);
        if p.exists() {
            items.push(format!("'{}'", ps_escape(&p.to_string_lossy())));
        }
    }
    if items.is_empty() {
        return Err("バックアップ対象のデータがありません".into());
    }
    if let Some(parent) = zip_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if zip_path.exists() {
        let _ = std::fs::remove_file(zip_path);
    }
    let dst = ps_escape(&zip_path.to_string_lossy());
    let cmd = format!(
        "Compress-Archive -LiteralPath {} -DestinationPath '{}' -CompressionLevel Fastest -Force",
        items.join(","),
        dst
    );
    run_powershell(&cmd)?;
    let size = std::fs::metadata(zip_path).map(|m| m.len()).unwrap_or(0);
    Ok(format!("バックアップを書き出しました（{:.1} MB）", size as f64 / 1_048_576.0))
}

/// Validate a backup ZIP and replace the live DB/uploads/plugins with its
/// contents. The connection is closed while files are swapped, then reopened.
pub fn restore_backup(state: &mut crate::app::AppState, zip_path: &Path) -> Result<String, String> {
    let tmp = std::env::temp_dir().join(format!("sparkle-restore-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).map_err(|e| e.to_string())?;
    let cmd = format!(
        "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
        ps_escape(&zip_path.to_string_lossy()),
        ps_escape(&tmp.to_string_lossy())
    );
    if let Err(e) = run_powershell(&cmd) {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err(e);
    }
    let db_path = tmp.join("clips.db");
    if !db_path.exists() {
        let _ = std::fs::remove_dir_all(&tmp);
        return Err("バックアップに clips.db が含まれていません".into());
    }
    let check = Connection::open(&db_path).and_then(|c| {
        c.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
    });
    match check {
        Ok(s) if s.eq_ignore_ascii_case("ok") => {}
        _ => {
            let _ = std::fs::remove_dir_all(&tmp);
            return Err("バックアップDBの整合性チェックに失敗しました".into());
        }
    }

    // Close the live connection before replacing files.
    let placeholder = Connection::open_in_memory().map_err(|e| e.to_string())?;
    let old = std::mem::replace(&mut state.conn, placeholder);
    drop(old);
    let app = paths::app_data_dir();
    let apply = (|| -> Result<(), String> {
        for ext in ["-wal", "-shm"] {
            let _ = std::fs::remove_file(app.join(format!("clips.db{ext}")));
        }
        std::fs::copy(&db_path, app.join("clips.db")).map_err(|e| format!("DBの復元に失敗: {e}"))?;
        for dir in ["uploads", "plugins"] {
            let src = tmp.join(dir);
            if src.exists() {
                copy_dir(&src, &app.join(dir));
            }
        }
        let ns = tmp.join("native-state.json");
        if ns.exists() {
            let _ = std::fs::copy(&ns, app.join("native-state.json"));
        }
        Ok(())
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    state.conn = crate::db::open_connection().map_err(|e| format!("DB再接続に失敗: {e}"))?;
    apply?;
    let _ = crate::db::init_db(&state.conn);
    let _ = crate::db::delete_unused_tags(&state.conn);
    state.wallpaper_base = None;
    state.reload_data();
    state.home.metrics.clear();
    Ok("バックアップから復元しました".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_backup_creates_zip_with_db_and_uploads() {
        let root = std::env::temp_dir().join(format!("sparkle-backup-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let appdata = root.join("appdata");
        let app = appdata.join("Sparkle");
        std::fs::create_dir_all(app.join("uploads").join("thumbnails")).unwrap();
        std::fs::write(app.join("uploads").join("thumbnails").join("a.txt"), b"hello").unwrap();
        std::env::set_var("APPDATA", &appdata);
        let conn = Connection::open(app.join("clips.db")).unwrap();
        crate::db::init_db(&conn).unwrap();
        crate::db::set_setting(&conn, "backup_marker", "42").unwrap();
        let zip = root.join("backup.zip");
        let msg = export_backup(&conn, &zip).unwrap();
        assert!(msg.contains("MB"), "message: {msg}");
        assert!(zip.exists() && std::fs::metadata(&zip).unwrap().len() > 100);
        let _ = std::fs::remove_dir_all(&root);
    }
}
