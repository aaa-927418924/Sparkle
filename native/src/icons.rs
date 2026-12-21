use crate::gfx::Color;

const SVG_HOME: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 10.7 12 4l8.5 6.7v8.1a1.8 1.8 0 0 1-1.8 1.8h-3.8v-6.3H9.1v6.3H5.3a1.8 1.8 0 0 1-1.8-1.8z"/></svg>"#;
const SVG_MEMO: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="4.2" y="4.2" width="15.6" height="15.6" rx="3.2"/><path d="m7.8 12.2 2.8 2.8 5.8-6.2"/></svg>"#;
const SVG_PROJECTS: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3.5" y="4" width="17" height="16" rx="3.2"/><path d="M8.5 4.5v15M11.5 9h5.5M11.5 12h5.5M11.5 15h3.5"/></svg>"#;
const SVG_SPARKLE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="black" stroke="none"><path d="M11 3l1.9 5.1L18 10l-5.1 1.9L11 17l-1.9-5.1L4 10l5.1-1.9z"/><path d="M18.5 14l.9 2.3 2.3.9-2.3.9-.9 2.4-.9-2.4-2.3-.9 2.3-.9z"/></svg>"#;
const SVG_BACK: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M12.5 4.5 7 10l5.5 5.5"/></svg>"#;
const SVG_FORWARD: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="m7.5 4.5 5.5 5.5-5.5 5.5"/></svg>"#;
const SVG_MINIMIZE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="black" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><path d="M3 8h10"/></svg>"#;
const SVG_MAXIMIZE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="black" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><path d="M3 3h10v10H3z"/></svg>"#;
const SVG_RESTORE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="black" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><path d="M5 5V3h8v8h-2"/><path d="M3 5h8v8H3z"/></svg>"#;
const SVG_CLOSE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16" fill="none" stroke="black" stroke-width="1.25" stroke-linecap="round" stroke-linejoin="round"><path d="m4 4 8 8M12 4l-8 8"/></svg>"#;
const SVG_SIDEBAR_TOGGLE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 28 28" fill="none" stroke="black" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><rect x="3.5" y="4.5" width="21" height="19" rx="3.5"/><path d="M10.5 5v18"/></svg>"#;
const SVG_SEARCH: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/></svg>"#;
const SVG_STAR: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="m12 2.8 2.8 5.9 6.4.8-4.7 4.4 1.2 6.4L12 17.2l-5.7 3.1 1.2-6.4L2.8 9.5l6.4-.8z"/></svg>"#;
const SVG_STAR_FILLED: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="black" stroke="black" stroke-width="1.2" stroke-linejoin="round"><path d="m12 2.8 2.8 5.9 6.4.8-4.7 4.4 1.2 6.4L12 17.2l-5.7 3.1 1.2-6.4L2.8 9.5l6.4-.8z"/></svg>"#;
const SVG_CHECK: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="m5 12.5 4.5 4.5L19 7.5"/></svg>"#;
const SVG_PLUS: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 5v14M5 12h14"/></svg>"#;
const SVG_CHEVRON_DOWN: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 6" fill="none" stroke="black" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round"><path d="M1 1l4 4 4-4"/></svg>"#;
const SVG_CHECKBOX: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="4" y="4" width="16" height="16" rx="3.5"/><path d="m8 12.2 2.7 2.7L16.2 9"/></svg>"#;
const SVG_CALENDAR: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="black" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="3.5" y="5" width="17" height="15" rx="3"/><path d="M3.5 10h17M8 3v4M16 3v4"/></svg>"#;

const SVG_SETTINGS: &str = include_str!("../../frontend/icons/settings.svg");
const SVG_PIN: &str = include_str!("../../frontend/icons/clip2.svg");
const SVG_CLIPBOARD: &str = include_str!("../../frontend/icons/clipboard.svg");
const SVG_FOLDER: &str = include_str!("../../frontend/icons/folder.svg");
const SVG_PENCIL: &str = include_str!("../../frontend/icons/pencil.svg");
const SVG_TRASH: &str = include_str!("../../frontend/icons/trash.svg");
const SVG_CLIP: &str = include_str!("../../frontend/icons/clip.svg");
const SVG_SHARE: &str = include_str!("../../frontend/icons/share.svg");

pub fn svg_for(name: &str) -> Option<&'static str> {
    Some(match name {
        "home" => SVG_HOME,
        "memo" => SVG_MEMO,
        "projects" => SVG_PROJECTS,
        "sparkle" => SVG_SPARKLE,
        "back" => SVG_BACK,
        "forward" => SVG_FORWARD,
        "minimize" => SVG_MINIMIZE,
        "maximize" => SVG_MAXIMIZE,
        "restore" => SVG_RESTORE,
        "close" => SVG_CLOSE,
        "sidebar_toggle" => SVG_SIDEBAR_TOGGLE,
        "search" => SVG_SEARCH,
        "star" => SVG_STAR,
        "star_filled" => SVG_STAR_FILLED,
        "check" => SVG_CHECK,
        "plus" => SVG_PLUS,
        "chevron_down" => SVG_CHEVRON_DOWN,
        "checkbox" => SVG_CHECKBOX,
        "calendar" => SVG_CALENDAR,
        "settings" => SVG_SETTINGS,
        "pin" => SVG_PIN,
        "clipboard" => SVG_CLIPBOARD,
        "folder" => SVG_FOLDER,
        "pencil" => SVG_PENCIL,
        "trash" => SVG_TRASH,
        "clip" => SVG_CLIP,
        "share" => SVG_SHARE,
        _ => return None,
    })
}

/// Render an SVG icon to premultiplied BGRA tinted with `color`.
pub fn render_icon(name: &str, size_px: u32, color: Color) -> Option<(u32, u32, Vec<u8>)> {
    let svg = svg_for(name)?;
    render_svg_tinted(svg, size_px, color)
}

pub fn render_svg_tinted(svg: &str, size_px: u32, color: Color) -> Option<(u32, u32, Vec<u8>)> {
    let t = std::time::Instant::now();
    let out = render_svg_tinted_inner(svg, size_px, color);
    ICON_RENDER_NS.fetch_add(t.elapsed().as_nanos() as u64, std::sync::atomic::Ordering::Relaxed);
    out
}

pub static ICON_RENDER_NS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

pub fn icon_render_ms() -> f64 {
    ICON_RENDER_NS.load(std::sync::atomic::Ordering::Relaxed) as f64 / 1_000_000.0
}

fn render_svg_tinted_inner(svg: &str, size_px: u32, color: Color) -> Option<(u32, u32, Vec<u8>)> {
    let size = size_px.max(1);
    let opt = resvg::usvg::Options {
        ..Default::default()
    };
    let tree = resvg::usvg::Tree::from_str(svg, &opt).ok()?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size, size)?;
    let tree_size = tree.size();
    let tw = tree_size.width().max(1.0);
    let th = tree_size.height().max(1.0);
    let scale = (size as f32 / tw).min(size as f32 / th);
    let tx = (size as f32 - tw * scale) * 0.5;
    let ty = (size as f32 - th * scale) * 0.5;
    let transform = resvg::tiny_skia::Transform::from_scale(scale, scale).post_translate(tx, ty);
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    let src = pixmap.data();
    let mut out = vec![0u8; (size * size * 4) as usize];
    let cr = color.r() as u32;
    let cg = color.g() as u32;
    let cb = color.b() as u32;
    let ca = color.a() as u32;
    for i in 0..(size * size) as usize {
        let a = src[i * 4 + 3] as u32;
        let out_a = (a * ca) / 255;
        // Premultiplied RGBA for the software renderer.
        out[i * 4] = ((cr * out_a) / 255) as u8;
        out[i * 4 + 1] = ((cg * out_a) / 255) as u8;
        out[i * 4 + 2] = ((cb * out_a) / 255) as u8;
        out[i * 4 + 3] = out_a as u8;
    }
    Some((size, size, out))
}
