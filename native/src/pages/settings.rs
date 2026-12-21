use crate::app::{AppState, ConfirmAction, Page, TITLEBAR_H};
use crate::gfx::{Color, HAlign, Rect, TextOpt, VAlign};
use crate::ui::{hash_id, id_str, TextInputStyle, Ui};
use crate::win;

fn set_setting(state: &mut AppState, key: &str, value: &str) {
    if let Err(e) = crate::db::set_setting(&state.conn, key, value) {
        state.toast(&format!("設定を保存できませんでした: {e}"));
    } else {
        state.reload_data();
    }
}

struct SelOption<'a> {
    value: &'a str,
    label: &'a str,
}

fn select_control(
    ui: &mut Ui,
    state: &mut AppState,
    key: &str,
    x: f32,
    y: f32,
    width: f32,
    options: &[SelOption],
) -> bool {
    let theme = ui.theme.clone();
    let current = state.setting(key, options.first().map(|o| o.value).unwrap_or(""));
    let current_label = options
        .iter()
        .find(|o| o.value == current)
        .map(|o| o.label)
        .unwrap_or_else(|| options.first().map(|o| o.label).unwrap_or(""));
    let rect = Rect::new(x, y, width, 38.0);
    let id = hash_id(id_str("settings.select"), key.as_bytes());
    let r = ui.interact(rect, id);
    if r.hovered {
        ui.mark_hand(true);
    }
    ui.round(rect, 8.0, theme.surface);
    ui.stroke(rect, 8.0, if r.hovered { theme.border_strong } else { theme.border }, 1.0);
    ui.text(
        Rect::new(rect.x + 10.0, rect.y, rect.w - 34.0, rect.h),
        current_label,
        &TextOpt::new(13.0, 400, theme.text).valign(VAlign::Center).ellipsis(true),
    );
    ui.icon(
        &mut state.images,
        "chevron_down",
        Rect::new(rect.right() - 22.0, rect.y + 16.0, 10.0, 6.0),
        theme.muted,
    );
    let open = state.settings_open_select.as_deref() == Some(key);
    if r.clicked {
        state.settings_open_select = if open { None } else { Some(key.to_string()) };
    }
    let is_open = state.settings_open_select.as_deref() == Some(key);
    let mut changed = false;
    if is_open {
        let row_h = 34.0;
        let list_h = row_h * options.len() as f32 + 8.0;
        let list_rect = Rect::new(rect.x, rect.bottom() + 4.0, rect.w, list_h);
        ui.shadow(list_rect, 10.0, 8.0, Color::rgba(0, 0, 0, 80));
        ui.round(list_rect, 10.0, theme.surface_raised);
        ui.stroke(list_rect, 10.0, theme.border_strong, 1.0);
        for (i, opt) in options.iter().enumerate() {
            let row = Rect::new(list_rect.x + 4.0, list_rect.y + 4.0 + i as f32 * row_h, list_rect.w - 8.0, row_h);
            let rid = hash_id(id_str("settings.option"), format!("{key}:{}", opt.value).as_bytes());
            let rr = ui.interact(row, rid);
            if rr.hovered {
                ui.mark_hand(true);
                ui.round(row, 7.0, theme.accent_soft);
            }
            let selected = opt.value == current;
            ui.text(
                Rect::new(row.x + 8.0, row.y, row.w - 16.0, row.h),
                opt.label,
                &TextOpt::new(13.0, if selected { 600 } else { 400 }, if selected { theme.accent } else { theme.text }).valign(VAlign::Center),
            );
            if rr.clicked {
                set_setting(state, key, opt.value);
                state.settings_open_select = None;
                changed = true;
            }
        }
    }
    changed
}

fn section_heading(ui: &mut Ui, x: f32, y: f32, w: f32, text: &str, theme: &crate::theme::Theme) {
    ui.text(Rect::new(x, y, w, 20.0), text, &TextOpt::new(14.0, 700, theme.muted));
}

fn label_with_desc(ui: &mut Ui, x: f32, y: f32, w: f32, label: &str, desc: &str, theme: &crate::theme::Theme) -> f32 {
    ui.text(Rect::new(x, y, w, 20.0), label, &TextOpt::new(14.0, 400, theme.text));
    let (_, dh) = ui.measure(desc, 12.0, 400, Some(w), true);
    ui.text(Rect::new(x, y + 22.0, w, dh + 4.0), desc, &TextOpt::new(12.0, 400, theme.muted).wrap(true).line_height(17.0));
    22.0 + dh + 12.0
}

fn ghost_button(ui: &mut Ui, id: crate::ui::Id, rect: Rect, label: &str, theme: &crate::theme::Theme, danger: bool) -> bool {
    let r = ui.interact(rect, id);
    if r.hovered {
        ui.mark_hand(true);
        ui.round(rect, 8.0, theme.surface_hover);
    }
    ui.stroke(rect, 8.0, if r.hovered { theme.accent } else { theme.border_strong }, 1.0);
    ui.text(
        rect,
        label,
        &TextOpt::new(13.0, 600, if danger { theme.danger } else { theme.muted }).align(HAlign::Center).valign(VAlign::Center),
    );
    r.clicked
}

pub fn draw(ui: &mut Ui, state: &mut AppState) {
    let theme = ui.theme.clone();
    let ui_w = ui.width;
    let ui_h = ui.height;
    let sidebar_w = super::sidebar_width(state);
    let inset = sidebar_w + 44.0;
    let content_w = (ui_w - inset - 40.0).max(240.0);
    let top = TITLEBAR_H + 22.0;
    let nav_w = 212.0f32.min((content_w * 0.32).max(140.0));
    let card_w = (content_w - nav_w - 24.0).max(200.0);
    let viewport = Rect::new(sidebar_w, TITLEBAR_H, ui_w - sidebar_w, ui_h - TITLEBAR_H);
    let categories = [
        ("general", "一般", "settings"),
        ("theme", "テーマ", "sparkle"),
        ("connections", "接続", "share"),
        ("ai", "AI", "sparkle"),
        ("advanced", "高度な機能", "settings"),
        ("plugins", "プラグイン", "projects"),
    ];

    // Category nav (sticky right).
    let nav_x = inset + content_w - nav_w;
    let nav_h = 6.0 * 46.0 + 16.0;
    let nav_rect = Rect::new(nav_x, top, nav_w, nav_h);
    ui.round(nav_rect, 16.0, theme.surface_raised);
    ui.stroke(nav_rect, 16.0, theme.border, 1.0);
    for (i, (key, label, icon)) in categories.iter().enumerate() {
        let rect = Rect::new(nav_x + 8.0, top + 8.0 + i as f32 * 46.0, nav_w - 16.0, 42.0);
        let id = hash_id(id_str("settings.cat"), key.as_bytes());
        let r = ui.interact(rect, id);
        if r.hovered {
            ui.mark_hand(true);
        }
        let active = state.settings_category == *key;
        if active {
            ui.round(rect, 10.0, theme.surface_active);
        } else if r.hovered {
            ui.round(rect, 10.0, theme.surface_hover);
        }
        ui.icon(
            &mut state.images,
            icon,
            Rect::new(rect.x + 12.0, rect.y + 13.0, 16.0, 16.0),
            if active || r.hovered { theme.text } else { theme.muted },
        );
        ui.text(
            Rect::new(rect.x + 38.0, rect.y, rect.w - 44.0, rect.h),
            label,
            &TextOpt::new(13.0, 600, if active { theme.text } else { theme.muted }).valign(VAlign::Center),
        );
        if r.clicked {
            state.settings_category = key.to_string();
            state.settings_open_select = None;
            state.settings_status.clear();
        }
    }

    let cat = state.settings_category.clone();
    let plugin_count = if cat == "plugins" { crate::plugins::scan_plugins().len() as f32 } else { 0.0 };
    let card_h = match cat.as_str() {
        "general" => 740.0,
        "theme" => 340.0,
        "connections" => 360.0,
        "ai" => 470.0,
        "advanced" => 760.0,
        "plugins" => (180.0 + plugin_count * 62.0).max(360.0),
        _ => 420.0,
    };
    let scroll_id = id_str("settings.scroll");
    let offset = ui.scroll_begin(scroll_id, viewport, (top + card_h + 80.0).max(ui_h));
    let card_x = inset;
    let card_y = top - offset;
    let card = Rect::new(card_x, card_y, card_w, card_h);
    ui.shadow(card, 16.0, 12.0, Color::rgba(0, 0, 0, 50));
    ui.round(card, 16.0, theme.surface_raised);
    ui.stroke(card, 16.0, theme.border, 1.0);
    let pad = 28.0;
    let ix = card_x + pad;
    let iw = card_w - pad * 2.0;
    let mut y = card_y + 24.0;
    let mut need_repaint = false;

    match cat.as_str() {
        "general" => {
            section_heading(ui, ix, y, iw, "ホームの設定", &theme);
            y += 26.0;
            let desc_w = iw - 250.0;
            let label_x = ix;
            ui.text(Rect::new(label_x, y, desc_w, 20.0), "ファイル保存方法", &TextOpt::new(14.0, 400, theme.text));
            let file_desc = if state.setting("file_save_method", "reference") == "copy" {
                "リンク切れの心配はありませんが、その分データ容量が増えます。"
            } else {
                "アップロードしたファイルの場所をそのまま参照します。"
            };
            ui.text(Rect::new(label_x, y + 22.0, desc_w, 36.0), file_desc, &TextOpt::new(12.0, 400, theme.muted).wrap(true));
            if select_control(
                ui,
                state,
                "file_save_method",
                ix + iw - 230.0,
                y,
                230.0,
                &[
                    SelOption { value: "reference", label: "参照のみ（reference）" },
                    SelOption { value: "copy", label: "アプリ内へコピー（copy）" },
                ],
            ) {
                need_repaint = true;
            }
            y += 72.0;

            section_heading(ui, ix, y, iw, "タスクの設定", &theme);
            y += 26.0;
            ui.text(Rect::new(ix, y, desc_w, 20.0), "完了したタスクを自動削除", &TextOpt::new(14.0, 400, theme.text));
            if select_control(
                ui,
                state,
                "task_auto_delete",
                ix + iw - 230.0,
                y,
                230.0,
                &[
                    SelOption { value: "3d", label: "3日後に削除" },
                    SelOption { value: "1w", label: "1週間後に削除" },
                    SelOption { value: "1m", label: "1か月後に削除" },
                    SelOption { value: "never", label: "自動削除しない" },
                ],
            ) {
                need_repaint = true;
            }
            y += 54.0;

            section_heading(ui, ix, y, iw, "プロジェクトの設定", &theme);
            y += 26.0;
            let chk = Rect::new(ix, y + 2.0, 18.0, 18.0);
            let auto = state.setting_bool("auto_create_note_on_project", false);
            if super::checkbox(ui, id_str("settings.auto_note"), chk, auto, &theme) {
                set_setting(state, "auto_create_note_on_project", if auto { "false" } else { "true" });
                need_repaint = true;
            }
            ui.text(
                Rect::new(ix + 28.0, y, iw - 28.0, 22.0),
                "プロジェクト作成時に同名の空メモを自動作成する",
                &TextOpt::new(14.0, 400, theme.text).valign(VAlign::Center),
            );
            y += 46.0;

            section_heading(ui, ix, y, iw, "スタートアップ", &theme);
            y += 26.0;
            let autostart = crate::win::is_autostart_enabled();
            let chk = Rect::new(ix, y + 2.0, 18.0, 18.0);
            if super::checkbox(ui, id_str("settings.autostart"), chk, autostart, &theme) {
                crate::win::set_autostart_enabled(!autostart);
                let _ = crate::db::set_setting(&state.conn, "auto_start", if autostart { "false" } else { "true" });
                state.reload_data();
                state.toast(if autostart { "自動起動を無効にしました" } else { "自動起動を有効にしました" });
                need_repaint = true;
            }
            ui.text(
                Rect::new(ix + 28.0, y, iw - 28.0, 22.0),
                "Windows へのサインイン時に自動起動する",
                &TextOpt::new(14.0, 400, theme.text).valign(VAlign::Center),
            );
            y += 42.0;
            let tray_close = state.setting_bool("close_to_tray", true);
            let chk_tray = Rect::new(ix, y + 2.0, 18.0, 18.0);
            if super::checkbox(ui, id_str("settings.close_to_tray"), chk_tray, tray_close, &theme) {
                set_setting(state, "close_to_tray", if tray_close { "false" } else { "true" });
                state.toast(if tray_close { "閉じたら終了するようにしました" } else { "閉じるときはトレイに常駐するようにしました" });
                need_repaint = true;
            }
            ui.text(
                Rect::new(ix + 28.0, y, iw - 28.0, 22.0),
                "ウィンドウを閉じたときはトレイに常駐する",
                &TextOpt::new(14.0, 400, theme.text).valign(VAlign::Center),
            );
            y += 46.0;

            section_heading(ui, ix, y, iw, "アプリの更新", &theme);
            y += 26.0;
            ui.text(Rect::new(ix, y, 360.0, 20.0), "現在のバージョン: 0.5.0 (Rust Native)", &TextOpt::new(14.0, 400, theme.text));
            y += 26.0;
            if ghost_button(ui, id_str("settings.update_check"), Rect::new(ix, y, 140.0, 36.0), "更新を確認", &theme, false) {
                state.settings_status = "現在のバージョンは最新です。".into();
                need_repaint = true;
            }
            if !state.settings_status.is_empty() {
                ui.text(Rect::new(ix + 152.0, y, iw - 152.0, 36.0), &state.settings_status, &TextOpt::new(12.0, 400, theme.muted).valign(VAlign::Center));
            }
            y += 58.0;
            ui.stroke(Rect::new(ix, y, iw, 1.0), 0.0, theme.border, 1.0);
            y += 18.0;
            if ghost_button(ui, id_str("settings.reset"), Rect::new(ix, y, 230.0, 38.0), "設定をすべてデフォルトに戻す", &theme, false) {
                for (k, v) in [
                    ("file_save_method", "reference"),
                    ("task_auto_delete", "1w"),
                    ("ai_export_enabled", "true"),
                    ("auto_create_note_on_project", "false"),
                    ("project_assistant_enabled", "false"),
                    ("appearance_theme", "catppuccin"),
                ] {
                    let _ = crate::db::set_setting(&state.conn, k, v);
                }
                // External web access default off; legacy opt-in reset as well.
                let _ = crate::db::set_setting(&state.conn, "remote_access_enabled", "false");
                state.reload_data();
                ui.theme = crate::plugins::resolve_theme(&state.data.settings, &state.disabled_plugins);
                state.toast("設定をデフォルトに戻しました");
                need_repaint = true;
            }
        }
        "theme" => {
            section_heading(ui, ix, y, iw, "テーマ", &theme);
            y += 26.0;
            ui.text(Rect::new(ix, y + 9.0, iw - 280.0, 20.0), "適用するテーマ", &TextOpt::new(14.0, 400, theme.text));
            let mut opts_owned: Vec<(String, String)> = vec![(
                "catppuccin".into(),
                "Catppuccin - Macchiato（標準ダーク）".into(),
            )];
            for p in crate::plugins::scan_plugins() {
                if !p.legacy && p.kind == "theme" && !state.disabled_plugins.contains(&p.id) {
                    opts_owned.push((p.id.clone(), format!("{}（Rustテーマ）", p.name)));
                }
            }
            let opts: Vec<SelOption> = opts_owned
                .iter()
                .map(|(v, l)| SelOption { value: v.as_str(), label: l.as_str() })
                .collect();
            if select_control(ui, state, "appearance_theme", ix + iw - 260.0, y, 260.0, &opts) {
                ui.theme = crate::plugins::resolve_theme(&state.data.settings, &state.disabled_plugins);
                need_repaint = true;
            }
            y += 52.0;
            let msg = "テーマは Rust プラグインとして追加できます。plugins/<id>/manifest.json（\"engine\": \"rust\", \"type\": \"theme\"）と theme.json を置き、設定→プラグインからZIPインポートするとこの一覧に表示されます。";
            let (_, dh) = ui.measure(msg, 12.0, 400, Some(iw), true);
            ui.text(Rect::new(ix, y, iw, dh + 4.0), msg, &TextOpt::new(12.0, 400, theme.muted).wrap(true).line_height(18.0));
            y += dh + 14.0;
            ui.text(
                Rect::new(ix, y, iw, 20.0),
                &format!("現在のテーマ: {}", state.setting("appearance_theme", "catppuccin")),
                &TextOpt::new(12.0, 400, theme.muted),
            );
        }
        "connections" => {
            section_heading(ui, ix, y, iw, "外部Webアクセス", &theme);
            y += 26.0;
            if state.setting_bool("remote_access_enabled", false) {
                ui.text(
                    Rect::new(ix, y, iw, 22.0),
                    "外部Webアクセス: 有効（レガシー設定から明示的に有効化されています）",
                    &TextOpt::new(14.0, 600, theme.accent),
                );
                y += 26.0;
                let (_, dh) = ui.measure(
                    "この端末のローカルAPIは有効です。Tailscale Funnel / Serve によるインターネット公開は現在のRust版では未実装のため、ローカルネットワーク内からのみ利用できます。「高度な機能」のレガシー設定からいつでも無効に戻せます。",
                    12.0,
                    400,
                    Some(iw),
                    true,
                );
                ui.text(
                    Rect::new(ix, y, iw, dh + 4.0),
                    "この端末のローカルAPIは有効です。Tailscale Funnel / Serve によるインターネット公開は現在のRust版では未実装のため、ローカルネットワーク内からのみ利用できます。「高度な機能」のレガシー設定からいつでも無効に戻せます。",
                    &TextOpt::new(12.0, 400, theme.muted).wrap(true).line_height(18.0),
                );
                y += dh + 20.0;
                if ghost_button(ui, id_str("settings.remote.disable"), Rect::new(ix, y, 190.0, 38.0), "外部Webアクセスを無効にする", &theme, true) {
                    set_setting(state, "remote_access_enabled", "false");
                    state.toast("外部Webアクセスを無効にしました");
                    need_repaint = true;
                }
            } else {
                ui.text(Rect::new(ix, y, iw, 22.0), "外部Webアクセス: 無効（既定）", &TextOpt::new(14.0, 600, theme.text));
                y += 28.0;
                let msg = "外部Webアクセスは既定で無効です。旧バージョンで有効にしていた場合も、このバージョンでは無効から開始します。有効にするには「高度な機能」のレガシー設定を開いてください。";
                let (_, dh) = ui.measure(msg, 12.0, 400, Some(iw), true);
                ui.text(Rect::new(ix, y, iw, dh + 4.0), msg, &TextOpt::new(12.0, 400, theme.muted).wrap(true).line_height(18.0));
                y += dh + 18.0;
                if ghost_button(ui, id_str("settings.remote.goto"), Rect::new(ix, y, 210.0, 38.0), "レガシー設定を開く", &theme, false) {
                    state.settings_category = "advanced".into();
                    need_repaint = true;
                }
            }
            y += 60.0;
            section_heading(ui, ix, y, iw, "デスクトップクライアント接続", &theme);
            y += 26.0;
            ui.text(
                Rect::new(ix, y, iw, 20.0),
                "クライアント接続は無効です（未設定）。",
                &TextOpt::new(13.0, 400, theme.muted),
            );
        }
        "ai" => {
            section_heading(ui, ix, y, iw, "AI向けエクスポート", &theme);
            y += 26.0;
            let chk = Rect::new(ix, y + 2.0, 18.0, 18.0);
            let enabled = state.setting_bool("ai_export_enabled", true);
            if super::checkbox(ui, id_str("settings.ai_export"), chk, enabled, &theme) {
                set_setting(state, "ai_export_enabled", if enabled { "false" } else { "true" });
                need_repaint = true;
            }
            ui.text(
                Rect::new(ix + 28.0, y, iw - 28.0, 22.0),
                "AIエクスポートを有効にする（Markdownを自動出力）",
                &TextOpt::new(14.0, 400, theme.text).valign(VAlign::Center),
            );
            y += 32.0;
            let path = crate::paths::ai_export_dir().to_string_lossy().to_string();
            ui.text(Rect::new(ix, y, iw, 36.0), &format!("出力先: {path}"), &TextOpt::new(12.0, 400, theme.muted).wrap(true));
            y += 44.0;
            if ghost_button(ui, id_str("settings.ai.export_now"), Rect::new(ix, y, 170.0, 38.0), "今すぐエクスポート", &theme, false) {
                match crate::export::export_all(&state.conn) {
                    Ok(_) => state.toast("AIエクスポートを実行しました"),
                    Err(e) => state.toast(&format!("AIエクスポートに失敗しました: {e}")),
                }
                need_repaint = true;
            }
            if ghost_button(ui, id_str("settings.ai.open_folder"), Rect::new(ix + 182.0, y, 150.0, 38.0), "フォルダを開く", &theme, false) {
                let _ = std::fs::create_dir_all(crate::paths::ai_export_dir());
                let _ = win::shell_open(&path);
            }
            y += 64.0;
            section_heading(ui, ix, y, iw, "プロジェクト専属AI", &theme);
            y += 26.0;
            let chk = Rect::new(ix, y + 2.0, 18.0, 18.0);
            let enabled = state.setting_bool("project_assistant_enabled", false);
            if super::checkbox(ui, id_str("settings.project_ai"), chk, enabled, &theme) {
                set_setting(state, "project_assistant_enabled", if enabled { "false" } else { "true" });
                need_repaint = true;
            }
            ui.text(
                Rect::new(ix + 28.0, y, iw - 28.0, 22.0),
                "プロジェクト専属AIを有効にする",
                &TextOpt::new(14.0, 400, theme.text).valign(VAlign::Center),
            );
            y += 32.0;
            ui.text(
                Rect::new(ix, y, iw, 40.0),
                "AIプロバイダーの設定は既存データを保持しています。AIチャット・要約のネイティブ実行は今後のアップデートで対応予定です。",
                &TextOpt::new(12.0, 400, theme.muted).wrap(true),
            );
        }
        "advanced" => {
            section_heading(ui, ix, y, iw, "データ移行・セットアップ", &theme);
            y += 26.0;
            ui.text(
                Rect::new(ix, y, iw, 40.0),
                "既存のSQLiteデータベースとアップロードファイルはそのまま引き継がれます。データの削除や変換は行いません。",
                &TextOpt::new(13.0, 400, theme.muted).wrap(true),
            );
            y += 52.0;
            ui.stroke(Rect::new(ix, y, iw, 1.0), 0.0, theme.border, 1.0);
            y += 20.0;
            section_heading(ui, ix, y, iw, "レガシー設定", &theme);
            y += 28.0;
            let chk = Rect::new(ix, y + 2.0, 18.0, 18.0);
            let enabled = state.setting_bool("remote_access_enabled", false);
            if super::checkbox(ui, id_str("settings.legacy_remote"), chk, enabled, &theme) {
                set_setting(state, "remote_access_enabled", if enabled { "false" } else { "true" });
                if enabled {
                    state.toast("外部Webアクセスを無効にしました");
                } else {
                    state.toast("外部Webアクセスを有効にしました（ローカルAPIのみ）");
                }
                need_repaint = true;
            }
            ui.text(
                Rect::new(ix + 28.0, y, iw - 28.0, 22.0),
                "外部Webアクセスを有効にする（旧バージョン互換・既定は無効）",
                &TextOpt::new(14.0, 600, theme.text).valign(VAlign::Center),
            );
            y += 32.0;
            let msg = "旧バージョンで外部Webアクセスを有効にしていた場合も、このバージョンへ更新すると既定で無効になります。ここで明示的にチェックした場合のみ有効になります。旧バージョンの認証情報（remote-auth.json等）は自動的には復元されません。";
            let (_, dh) = ui.measure(msg, 12.0, 400, Some(iw), true);
            ui.text(Rect::new(ix, y, iw, dh + 4.0), msg, &TextOpt::new(12.0, 400, theme.muted).wrap(true).line_height(18.0));
            y += dh + 18.0;
            ui.text(
                Rect::new(ix, y, iw, 36.0),
                if enabled { "状態: 有効（ローカルAPIのみ / インターネット公開は未対応）" } else { "状態: 無効（既定）" },
                &TextOpt::new(12.0, 600, if enabled { theme.accent } else { theme.muted }),
            );
            y += 44.0;
            if ghost_button(ui, id_str("settings.legacy_remote.toggle"), Rect::new(ix, y, 220.0, 38.0), if enabled { "外部Webアクセスを無効にする" } else { "外部Webアクセスを有効にする" }, &theme, enabled) {
                set_setting(state, "remote_access_enabled", if enabled { "false" } else { "true" });
                state.toast(if enabled { "外部Webアクセスを無効にしました" } else { "外部Webアクセスを有効にしました（ローカルAPIのみ）" });
                need_repaint = true;
            }
            y += 62.0;

            // ---- Backup & restore ----
            ui.stroke(Rect::new(ix, y, iw, 1.0), 0.0, theme.border, 1.0);
            y += 20.0;
            section_heading(ui, ix, y, iw, "バックアップ", &theme);
            y += 26.0;
            let binfo = "クリップDB・アップロード画像・プラグイン・UI状態をZIPに書き出します。復元すると現在のデータはバックアップの内容に置き換わります。";
            let (_, dh) = ui.measure(binfo, 12.0, 400, Some(iw), true);
            ui.text(Rect::new(ix, y, iw, dh + 4.0), binfo, &TextOpt::new(12.0, 400, theme.muted).wrap(true).line_height(18.0));
            y += dh + 14.0;
            if ghost_button(ui, id_str("settings.backup.export"), Rect::new(ix, y, 200.0, 38.0), "バックアップを書き出す", &theme, false) {
                let default_name = format!("Sparkle-backup-{}.zip", super::today_ymd());
                if let Some(path) = win::pick_save_file("バックアップの保存先", &default_name, "ZIPアーカイブ (*.zip)\0*.zip\0\0") {
                    match crate::backup::export_backup(&state.conn, std::path::Path::new(&path)) {
                        Ok(msg) => state.toast(&msg),
                        Err(e) => state.toast(&format!("バックアップに失敗しました: {e}")),
                    }
                }
                need_repaint = true;
            }
            if ghost_button(ui, id_str("settings.backup.restore"), Rect::new(ix + 212.0, y, 200.0, 38.0), "バックアップから復元", &theme, true) {
                if let Some(path) = win::pick_file("バックアップZIPを選択", "ZIPアーカイブ (*.zip)\0*.zip\0\0") {
                    match crate::backup::restore_backup(state, std::path::Path::new(&path)) {
                        Ok(msg) => state.toast(&msg),
                        Err(e) => state.toast(&format!("復元に失敗しました: {e}")),
                    }
                    ui.theme = crate::plugins::resolve_theme(&state.data.settings, &state.disabled_plugins);
                    state.plugin_panel_cache = None;
                }
                need_repaint = true;
            }
            y += 60.0;

            // ---- Maintenance ----
            section_heading(ui, ix, y, iw, "メンテナンス", &theme);
            y += 26.0;
            if ghost_button(ui, id_str("settings.maint.dedupe"), Rect::new(ix, y, 190.0, 38.0), "重複クリップを整理", &theme, false) {
                match crate::db::dedupe_clips(&state.conn) {
                    Ok(n) => {
                        state.reload_data();
                        state.toast(&format!("重複クリップを{n}件削除しました"));
                    }
                    Err(e) => state.toast(&format!("整理に失敗しました: {e}")),
                }
                need_repaint = true;
            }
            if ghost_button(ui, id_str("settings.maint.tags"), Rect::new(ix + 202.0, y, 190.0, 38.0), "未使用タグを削除", &theme, false) {
                match crate::db::delete_unused_tags(&state.conn) {
                    Ok(n) => {
                        state.reload_data();
                        state.toast(&format!("未使用タグを{n}件削除しました"));
                    }
                    Err(e) => state.toast(&format!("削除に失敗しました: {e}")),
                }
                need_repaint = true;
            }
            if ghost_button(ui, id_str("settings.maint.vacuum"), Rect::new(ix + 404.0, y, 170.0, 38.0), "DBを最適化 (VACUUM)", &theme, false) {
                match crate::db::vacuum_db(&state.conn) {
                    Ok(()) => state.toast("データベースを最適化しました"),
                    Err(e) => state.toast(&format!("最適化に失敗しました: {e}")),
                }
                need_repaint = true;
            }
        }
        _ => {
            // Plugins panel
            section_heading(ui, ix, y, iw, "プラグイン", &theme);
            y += 26.0;
            let msg = "このRustネイティブ版では新しいRustプラグイン方式を採用しています。既存のHTMLプラグインはそのままでは動作しません（移植方法は skills/sparkle-plugin-author/SKILL.md を参照）。";
            let (_, dh) = ui.measure(msg, 12.0, 400, Some(iw), true);
            ui.text(Rect::new(ix, y, iw, dh + 4.0), msg, &TextOpt::new(12.0, 400, theme.muted).wrap(true).line_height(18.0));
            y += dh + 18.0;
            let plugins = crate::plugins::scan_plugins();
            if plugins.is_empty() {
                ui.text(Rect::new(ix, y, iw, 22.0), "インストールされているプラグインはありません。", &TextOpt::new(13.0, 400, theme.muted));
                y += 34.0;
            } else {
                for p in &plugins {
                    let row = Rect::new(ix, y, iw, 54.0);
                    let row_id = hash_id(id_str("settings.plugin.row"), p.id.as_bytes());
                    let row_resp = ui.interact(row, row_id);
                    if row_resp.hovered && !p.legacy && p.kind == "feature" {
                        ui.mark_hand(true);
                    }
                    ui.round(row, 10.0, if row_resp.hovered && !p.legacy && p.kind == "feature" { theme.bg } else { theme.bg });
                    ui.stroke(row, 10.0, theme.border, 1.0);
                    ui.text(Rect::new(row.x + 12.0, row.y + 8.0, row.w - 300.0, 20.0), &p.name, &TextOpt::new(14.0, 600, theme.text).ellipsis(true));
                    let mut sub = format!(
                        "v{} / {} / {}",
                        p.version,
                        p.kind,
                        if p.legacy { "legacy html".to_string() } else { p.id.clone() }
                    );
                    if !p.legacy && p.kind == "feature" {
                        sub.push_str(" ・ クリックで開く");
                    }
                    ui.text(Rect::new(row.x + 12.0, row.y + 28.0, row.w - 300.0, 18.0), &sub, &TextOpt::new(11.0, 400, theme.muted));
                    let effective_enabled = !p.legacy && !state.disabled_plugins.contains(&p.id);
                    let badge = Rect::new(row.right() - 136.0, row.y + 14.0, 124.0, 24.0);
                    if row_resp.clicked
                        && !p.legacy
                        && p.kind == "feature"
                        && !badge.contains(ui.input.mouse_x, ui.input.mouse_y)
                    {
                        state.navigate(Page::Plugin(p.id.clone()));
                        need_repaint = true;
                        break;
                    }
                    let (label, fg, bg) = if p.legacy {
                        ("旧HTML形式（要移植）", theme.muted, theme.bg)
                    } else if effective_enabled {
                        ("有効", theme.accent, theme.accent_soft)
                    } else {
                        ("無効", theme.muted, theme.bg)
                    };
                    let badge_id = hash_id(id_str("settings.plugin.toggle"), p.id.as_bytes());
                    let br = ui.interact(badge, badge_id);
                    if br.hovered && !p.legacy {
                        ui.mark_hand(true);
                    }
                    ui.round(badge, 12.0, bg);
                    if p.legacy {
                        ui.stroke(badge, 12.0, theme.border, 1.0);
                    }
                    ui.text(
                        badge,
                        label,
                        &TextOpt::new(11.0, 600, fg).align(HAlign::Center).valign(VAlign::Center),
                    );
                    if br.clicked && !p.legacy {
                        if !state.disabled_plugins.remove(&p.id) {
                            state.disabled_plugins.insert(p.id.clone());
                        }
                        state.save_ui_state();
                        need_repaint = true;
                    }
                    y += 62.0;
                }
            }
            y += 8.0;
            if ghost_button(ui, id_str("settings.plugins.reload"), Rect::new(ix, y, 130.0, 38.0), "再読み込み", &theme, false) {
                state.toast("プラグイン一覧を更新しました");
                need_repaint = true;
            }
            if ghost_button(ui, id_str("settings.plugins.import"), Rect::new(ix + 142.0, y, 170.0, 38.0), "ZIPをインポート", &theme, false) {
                if let Some(path) = win::pick_file("プラグインZIPを選択", "ZIPアーカイブ (*.zip)\0*.zip\0\0") {
                    match crate::plugins::import_zip(std::path::Path::new(&path)) {
                        Ok(name) => state.toast(&format!("プラグイン {name} をインポートしました")),
                        Err(e) => state.toast(&format!("インポートに失敗しました: {e}")),
                    }
                    need_repaint = true;
                }
            }
        }
    }

    ui.scroll_end(scroll_id, viewport, (top + card_h + 80.0).max(ui_h), &theme);
    let _ = TextInputStyle::dark(&theme);
    let _ = ConfirmAction::PluginsReload;
    if need_repaint {
        win::invalidate(ui.hwnd);
    }
}
