use crate::db;
use crate::paths;
use rusqlite::{params, Connection};
use serde_json::{json, Value};
use std::io::Read;
use std::sync::Arc;
use tiny_http::{Header, Method, Request, Response, Server};

pub const WM_APP_DATA: u32 = 0x8003;

fn decode_base64(input: &str) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf = 0u32;
    let mut bits = 0u32;
    for b in input.bytes() {
        if b == b'=' || b == b'\r' || b == b'\n' || b == b' ' || b == b'\t' {
            continue;
        }
        let v = match b {
            b'A'..=b'Z' => (b - b'A') as u32,
            b'a'..=b'z' => (b - b'a' + 26) as u32,
            b'0'..=b'9' => (b - b'0' + 52) as u32,
            b'+' => 62,
            b'/' => 63,
            _ => return Err("invalid base64".into()),
        };
        buf = (buf << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xFF) as u8);
        }
    }
    Ok(out)
}

fn json_response(value: Value, status: u16) -> Response<std::io::Cursor<Vec<u8>>> {
    let body = serde_json::to_vec(&value).unwrap_or_else(|_| b"{}".to_vec());
    let mut resp = Response::from_data(body).with_status_code(status);
    let _ = resp.add_header(Header::from_bytes(&b"Content-Type"[..], &b"application/json; charset=utf-8"[..]).unwrap());
    let _ = resp.add_header(Header::from_bytes(&b"Access-Control-Allow-Origin"[..], &b"*"[..]).unwrap());
    let _ = resp.add_header(Header::from_bytes(&b"Access-Control-Allow-Methods"[..], &b"GET, POST, PUT, PATCH, DELETE, OPTIONS"[..]).unwrap());
    let _ = resp.add_header(Header::from_bytes(&b"Access-Control-Allow-Headers"[..], &b"Content-Type, Accept, Authorization"[..]).unwrap());
    let _ = resp.add_header(Header::from_bytes(&b"Access-Control-Allow-Private-Network"[..], &b"true"[..]).unwrap());
    resp
}

fn clip_json(conn: &Connection, id: i64) -> Option<Value> {
    let data = db::load_all(conn).ok()?;
    let clip = data.clips.into_iter().find(|c| c.id == id)?;
    Some(json!({
        "id": clip.id,
        "url": clip.url,
        "title": clip.title,
        "thumbnail_url": clip.thumbnail_url,
        "comment": clip.comment,
        "category_id": clip.category_id,
        "is_favorite": clip.is_favorite,
        "created_at": clip.created_at,
        "clip_type": clip.clip_type,
        "file_ref": clip.file_ref,
        "file_size": clip.file_size,
        "is_folder": clip.is_folder,
        "project_id": clip.project_id,
        "project_ids": clip.project_ids,
        "tags": clip.tags.iter().map(|t| json!({"id": t.id, "name": t.name})).collect::<Vec<_>>(),
    }))
}

fn notify_ui(hwnd: isize) {
    unsafe {
        let hwnd = windows::Win32::Foundation::HWND(hwnd as *mut core::ffi::c_void);
        let _ = windows::Win32::UI::WindowsAndMessaging::PostMessageW(
            Some(hwnd),
            WM_APP_DATA,
            windows::Win32::Foundation::WPARAM(0),
            windows::Win32::Foundation::LPARAM(0),
        );
    }
}

fn upload_mime(path: &std::path::Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        Some("svg") => "image/svg+xml",
        Some("json") => "application/json",
        Some("css") => "text/css",
        Some("js") => "text/javascript",
        Some("txt") | Some("md") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// Serve files below the uploads directory (`/uploads/thumbnails/<file>` etc.).
fn serve_upload(path: &str) -> Response<std::io::Cursor<Vec<u8>>> {
    let not_found = || json_response(json!({"detail": "Not Found"}), 404);
    let Ok(rel) = percent_decode(path.trim_start_matches("/uploads/")) else { return not_found() };
    let mut full = paths::uploads_dir();
    for part in rel.split('/') {
        if part.is_empty() || part == "." || part == ".." || part.contains('\\') || part.contains(':') {
            return not_found();
        }
        full.push(part);
    }
    match std::fs::read(&full) {
        Ok(bytes) => {
            let mut resp = Response::from_data(bytes).with_status_code(200);
            let mime = upload_mime(&full);
            if let Ok(h) = Header::from_bytes(&b"Content-Type"[..], mime.as_bytes()) {
                let _ = resp.add_header(h);
            }
            if let Ok(h) = Header::from_bytes(&b"Access-Control-Allow-Origin"[..], &b"*"[..]) {
                let _ = resp.add_header(h);
            }
            if let Ok(h) = Header::from_bytes(&b"Access-Control-Allow-Private-Network"[..], &b"true"[..]) {
                let _ = resp.add_header(h);
            }
            if let Ok(h) = Header::from_bytes(&b"Cache-Control"[..], &b"public, max-age=3600"[..]) {
                let _ = resp.add_header(h);
            }
            resp
        }
        Err(_) => not_found(),
    }
}

fn handle(mut request: Request, hwnd: isize, port: u16) {
    let method = request.method().clone();
    let url = request.url().to_string();
    let path = url.split('?').next().unwrap_or("").to_string();
    let query = url.split_once('?').map(|(_, q)| q.to_string()).unwrap_or_default();
    if method == Method::Options {
        // 204 must be sent with no body/Content-Length; a body here makes Chrome
        // reject the CORS preflight so the extension can't reach the backend.
        let mut resp = Response::empty(204);
        let _ = resp.add_header(Header::from_bytes(&b"Access-Control-Allow-Origin"[..], &b"*"[..]).unwrap());
        let _ = resp.add_header(Header::from_bytes(&b"Access-Control-Allow-Methods"[..], &b"GET, POST, PUT, PATCH, DELETE, OPTIONS"[..]).unwrap());
        let _ = resp.add_header(Header::from_bytes(&b"Access-Control-Allow-Headers"[..], &b"Content-Type, Accept, Authorization"[..]).unwrap());
        let _ = resp.add_header(Header::from_bytes(&b"Access-Control-Allow-Private-Network"[..], &b"true"[..]).unwrap());
        let _ = resp.add_header(Header::from_bytes(&b"Access-Control-Max-Age"[..], &b"86400"[..]).unwrap());
        let _ = request.respond(resp);
        return;
    }
    let mut body = Vec::new();
    let _ = request.as_reader().read_to_end(&mut body);
    if method.as_str() == "GET" && path.starts_with("/uploads/") {
        let _ = request.respond(serve_upload(&path));
        return;
    }
    let Ok(conn) = db::open_connection() else {
        let _ = request.respond(json_response(json!({"detail": "database unavailable"}), 500));
        return;
    };
    let mut notify = false;
    let response: (Value, u16) = match (method.as_str(), path.as_str()) {
        ("GET", "/health") => (json!({"status": "ok", "app": "Sparkle"}), 200),
        ("GET", "/categories") => match db::load_all(&conn) {
            Ok(d) => (
                Value::Array(d.categories.iter().map(|c| json!({"id": c.id, "name": c.name})).collect()),
                200,
            ),
            Err(e) => (json!({"detail": e.to_string()}), 500),
        },
        ("GET", "/tags") => match db::load_all(&conn) {
            Ok(d) => (
                Value::Array(d.tags.iter().map(|t| json!({"id": t.id, "name": t.name})).collect()),
                200,
            ),
            Err(e) => (json!({"detail": e.to_string()}), 500),
        },
        ("GET", "/projects") => match db::load_all(&conn) {
            Ok(d) => (
                Value::Array(
                    d.projects
                        .iter()
                        .map(|p| json!({"id": p.id, "name": p.name, "description": p.description, "is_done": p.is_done, "created_at": p.created_at}))
                        .collect(),
                ),
                200,
            ),
            Err(e) => (json!({"detail": e.to_string()}), 500),
        },
        ("GET", "/clips") => match db::load_all(&conn) {
            Ok(d) => {
                let url_filter = query
                    .split('&')
                    .find_map(|kv| kv.strip_prefix("url="))
                    .map(|v| percent_decode(v).unwrap_or_default());
                let items: Vec<Value> = d
                    .clips
                    .iter()
                    .filter(|c| url_filter.as_deref().map(|u| c.url == u).unwrap_or(true))
                    .map(|c| {
                        json!({
                            "id": c.id, "url": c.url, "title": c.title, "thumbnail_url": c.thumbnail_url,
                            "comment": c.comment, "is_favorite": c.is_favorite, "created_at": c.created_at,
                            "category_id": c.category_id, "project_id": c.project_id, "project_ids": c.project_ids,
                            "clip_type": c.clip_type, "tags": c.tags.iter().map(|t| json!({"id": t.id, "name": t.name})).collect::<Vec<_>>(),
                        })
                    })
                    .collect();
                (Value::Array(items), 200)
            }
            Err(e) => (json!({"detail": e.to_string()}), 500),
        },
        ("POST", "/clips") => {
            let v: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
            let url = v.get("url").and_then(|x| x.as_str()).unwrap_or("").to_string();
            if url.is_empty() {
                (json!({"detail": "url is required"}), 400)
            } else {
                let title = v.get("title").and_then(|x| x.as_str()).map(|s| s.to_string());
                let thumbnail = v.get("thumbnail_url").and_then(|x| x.as_str()).map(|s| s.to_string());
                let comment = v.get("comment").and_then(|x| x.as_str()).map(|s| s.to_string());
                let category = v.get("category").and_then(|x| x.as_str()).map(|s| s.to_string());
                let tags: Vec<String> = v
                    .get("tags")
                    .and_then(|x| x.as_array())
                    .map(|a| a.iter().filter_map(|t| t.as_str().map(|s| s.to_string())).collect())
                    .unwrap_or_default();
                let project_id = v.get("project_id").and_then(|x| x.as_i64());
                match insert_clip(&conn, &url, title.as_deref(), thumbnail.as_deref(), comment.as_deref(), category.as_deref(), &tags, project_id) {
                    Ok(id) => {
                        notify = true;
                        (clip_json(&conn, id).unwrap_or(json!({"id": id})), 201)
                    }
                    Err(e) => (json!({"detail": e.to_string()}), 500),
                }
            }
        }
        ("POST", "/uploads/thumbnail") => {
            let v: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
            let data_url = v.get("data_url").and_then(|x| x.as_str()).unwrap_or("");
            match save_data_url(data_url) {
                Ok(filename) => (json!({"url": format!("http://127.0.0.1:{port}/uploads/thumbnails/{filename}")}), 200),
                Err(e) => (json!({"detail": e}), 400),
            }
        }
        ("PATCH", p) if p.starts_with("/clips/") && p.ends_with("/favorite") => {
            let id: i64 = p.trim_start_matches("/clips/").trim_end_matches("/favorite").parse().unwrap_or(0);
            match db::toggle_favorite(&conn, id) {
                Ok(fav) => {
                    notify = true;
                    (json!({"id": id, "is_favorite": fav}), 200)
                }
                Err(e) => (json!({"detail": e.to_string()}), 500),
            }
        }
        ("DELETE", p) if p.starts_with("/clips/") => {
            let id: i64 = p.trim_start_matches("/clips/").parse().unwrap_or(0);
            match db::delete_clip(&conn, id) {
                Ok(()) => {
                    notify = true;
                    (json!({}), 204)
                }
                Err(e) => (json!({"detail": e.to_string()}), 500),
            }
        }
        _ => (json!({"detail": "Not Found"}), 404),
    };
    let _ = request.respond(json_response(response.0, response.1));
    if notify {
        notify_ui(hwnd);
    }
}

fn percent_decode(s: &str) -> Result<String, ()> {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(());
            }
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).map_err(|_| ())?;
            let v = u8::from_str_radix(hex, 16).map_err(|_| ())?;
            out.push(v);
            i += 3;
            continue;
        }
        if bytes[i] == b'+' {
            out.push(b' ');
        } else {
            out.push(bytes[i]);
        }
        i += 1;
    }
    String::from_utf8(out).map_err(|_| ())
}

fn insert_clip(
    conn: &Connection,
    url: &str,
    title: Option<&str>,
    thumbnail: Option<&str>,
    comment: Option<&str>,
    category: Option<&str>,
    tags: &[String],
    project_id: Option<i64>,
) -> rusqlite::Result<i64> {
    let category_id: Option<i64> = match category.map(str::trim).filter(|s| !s.is_empty()) {
        Some(name) => {
            conn.execute("INSERT OR IGNORE INTO categories(name) VALUES (?)", params![name])?;
            conn.query_row("SELECT id FROM categories WHERE name = ?", params![name], |r| r.get(0)).ok()
        }
        None => None,
    };
    conn.execute(
        "INSERT INTO clips(url, title, thumbnail_url, comment, category_id, project_id) VALUES (?, ?, ?, ?, ?, ?)",
        params![url, title, thumbnail, comment, category_id, project_id],
    )?;
    let id = conn.last_insert_rowid();
    for raw in tags {
        let name = raw.trim();
        if name.is_empty() {
            continue;
        }
        conn.execute("INSERT OR IGNORE INTO tags(name) VALUES (?)", params![name])?;
        if let Ok(tid) = conn.query_row("SELECT id FROM tags WHERE name = ?", params![name], |r| r.get::<_, i64>(0)) {
            conn.execute("INSERT OR IGNORE INTO clip_tags(clip_id, tag_id) VALUES (?, ?)", params![id, tid])?;
        }
    }
    let _ = db::increment_total_saved(conn);
    Ok(id)
}

fn save_data_url(data_url: &str) -> Result<String, String> {
    let trimmed = data_url.trim();
    let (meta, data) = trimmed.split_once(',').ok_or_else(|| "Invalid data URL format".to_string())?;
    if !meta.starts_with("data:") || !meta.ends_with(";base64") {
        return Err("Invalid data URL format".into());
    }
    let mime = meta.trim_start_matches("data:").trim_end_matches(";base64").to_lowercase();
    let ext = match mime.as_str() {
        "image/png" => "png",
        "image/jpeg" | "image/jpg" => "jpg",
        "image/webp" => "webp",
        "image/gif" => "gif",
        _ => return Err(format!("Unsupported image type: {mime}")),
    };
    let raw = decode_base64(data)?;
    if raw.is_empty() {
        return Err("Empty image data".into());
    }
    let dir = paths::thumbnails_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let filename = format!("{}.{}", &paths::sha256_hex(&raw)[..24], ext);
    std::fs::write(dir.join(&filename), &raw).map_err(|e| e.to_string())?;
    Ok(filename)
}

/// Starts the loopback HTTP API used by the Chrome extension. It is spawned in
/// a background thread after the first UI frame, so it never delays startup.
pub fn start(hwnd: isize) {
    let port: u16 = std::env::var("SPARKLE_PORT").ok().and_then(|s| s.parse().ok()).unwrap_or(8000);
    std::thread::spawn(move || {
        let addr = format!("127.0.0.1:{port}");
        let server = match Server::http(&addr) {
            Ok(s) => Arc::new(s),
            Err(e) => {
                let log = paths::app_data_dir().join("api-server.log");
                let _ = std::fs::write(&log, format!("bind {addr} failed: {e}"));
                return;
            }
        };
        for request in server.incoming_requests() {
            let srv = server.clone();
            std::thread::spawn(move || {
                let _ = &srv;
                handle(request, hwnd, port);
            });
        }
    });
}
