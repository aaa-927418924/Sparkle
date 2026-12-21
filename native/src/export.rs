use crate::db;
use crate::paths;
use rusqlite::Connection;

fn md_escape(s: &str) -> String {
    s.replace('\r', "")
}

pub fn export_all(conn: &Connection) -> Result<(), String> {
    let data = db::load_all(conn).map_err(|e| e.to_string())?;
    let dir = paths::ai_export_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let now = unsafe {
        let st = windows::Win32::System::SystemInformation::GetLocalTime();
        format!(
            "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
            st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond
        )
    };

    let mut clips = String::new();
    clips.push_str("# Sparkle Clips\n\n");
    for c in &data.clips {
        clips.push_str(&format!("## {} - {}\n\n", c.id, md_escape(c.display_title())));
        clips.push_str(&format!("- URL: {}\n", c.url));
        if let Some(cat) = &c.category {
            clips.push_str(&format!("- カテゴリ: {cat}\n"));
        }
        if !c.tags.is_empty() {
            let tags: Vec<&str> = c.tags.iter().map(|t| t.name.as_str()).collect();
            clips.push_str(&format!("- タグ: {}\n", tags.join(", ")));
        }
        if c.is_favorite {
            clips.push_str("- お気に入り: はい\n");
        }
        if let Some(comment) = &c.comment {
            if !comment.trim().is_empty() {
                clips.push_str(&format!("\n{}\n", md_escape(comment)));
            }
        }
        clips.push_str(&format!("\n- 作成日時: {}\n\n", c.created_at));
    }

    let mut notes = String::new();
    notes.push_str("# Sparkle Notes\n\n");
    for n in &data.notes {
        notes.push_str(&format!("## {} - {}\n\n", n.id, md_escape(&n.title)));
        if let Some(body) = &n.body {
            if !body.trim().is_empty() {
                notes.push_str(body);
                notes.push_str("\n\n");
            }
        }
        if !n.clips.is_empty() {
            notes.push_str("- 添付クリップ: ");
            let refs: Vec<String> = n.clips.iter().map(|c| format!("[{}](#clip-{})", c.display_title(), c.id)).collect();
            notes.push_str(&refs.join(", "));
            notes.push('\n');
        }
        notes.push_str(&format!("- 更新日時: {}\n\n", n.updated_at));
    }

    let mut tasks = String::new();
    tasks.push_str("# Sparkle Tasks\n\n");
    for t in &data.tasks {
        tasks.push_str(&format!(
            "- [{}] #{} {} (期限: {}, 優先度: {})\n",
            if t.is_done { "x" } else { " " },
            t.id,
            md_escape(&t.title),
            t.due_date.as_deref().unwrap_or("-"),
            t.priority.map(|p| p.to_string()).unwrap_or_else(|| "-".into())
        ));
    }

    let mut projects = String::new();
    projects.push_str("# Sparkle Projects\n\n");
    for p in &data.projects {
        projects.push_str(&format!("## {} - {}\n\n", p.id, md_escape(&p.name)));
        if let Some(desc) = &p.description {
            if !desc.trim().is_empty() {
                projects.push_str(&format!("{}\n\n", md_escape(desc)));
            }
        }
        projects.push_str(&format!("- 状態: {}\n- 作成日時: {}\n\n", if p.is_done { "完了" } else { "進行中" }, p.created_at));
    }

    let mut taxonomy = String::new();
    taxonomy.push_str("# Sparkle Taxonomy\n\n## カテゴリ\n\n");
    for c in &data.categories {
        taxonomy.push_str(&format!("- {}\n", c.name));
    }
    taxonomy.push_str("\n## タグ\n\n");
    for t in &data.tags {
        taxonomy.push_str(&format!("- {}\n", t.name));
    }

    let all = format!(
        "# Sparkle AI Export\n\n生成日時: {now}\n\n---\n\n{clips}\n---\n\n{notes}\n---\n\n{tasks}\n---\n\n{projects}\n\n---\n\n{taxonomy}\n"
    );
    let index = format!(
        "# Sparkle AI Export Index\n\n生成日時: {now}\n\n- [all.md](all.md): 全データをまとめたファイル\n- [clips.md](clips.md): クリップ一覧\n- [notes.md](notes.md): メモ一覧\n- [tasks.md](tasks.md): タスク一覧\n- [projects.md](projects.md): プロジェクト一覧\n- [taxonomy.md](taxonomy.md): カテゴリとタグ\n"
    );
    let readme = format!(
        "# Sparkle AI Export\n\nこのフォルダはSparkleのデータをAIツールで参照するためのMarkdownエクスポートです。\n\n生成日時: {now}\n\n- クリップ: {}\n- メモ: {}\n- タスク: {}\n- プロジェクト: {}\n",
        data.clips.len(),
        data.notes.len(),
        data.tasks.len(),
        data.projects.len()
    );

    let files: [(&str, String); 8] = [
        ("README.md", readme),
        ("index.md", index),
        ("all.md", all),
        ("clips.md", clips),
        ("notes.md", notes),
        ("tasks.md", tasks),
        ("projects.md", projects),
        ("taxonomy.md", taxonomy),
    ];
    for (name, content) in files {
        let target = dir.join(name);
        let tmp = dir.join(format!(".{name}.tmp"));
        std::fs::write(&tmp, content.as_bytes()).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, &target).map_err(|e| e.to_string())?;
    }
    Ok(())
}
