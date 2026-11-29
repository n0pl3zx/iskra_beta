//! Интерфейс «Искры»: вход, список чатов, переписка, отправка сообщений.

use crate::client::{Auth, ConnStatus, NetClient, NetEvent};
use crate::i18n;
use crate::protocol::*;
use crate::theme::*;
use crate::timefmt;
use egui::{
    Align, Align2, CentralPanel, Color32, ColorImage, Context, CursorIcon, FontFamily, FontId,
    Frame, Id, Key, Layout, Margin, Pos2, Rect, RichText, ScrollArea, Sense, Stroke, TextureOptions,
    TextEdit, Ui, Vec2,
};
use base64::Engine;
use image::GenericImageView;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

pub fn run(hosting: bool) {
    // Язык нужен ещё до создания окна: от него зависит заголовок.
    let cfg = load_config();
    let lang = cfg
        .language
        .as_deref()
        .and_then(crate::i18n::Lang::from_id)
        .unwrap_or(crate::i18n::Lang::Ru);
    crate::i18n::set(lang);
    let app_name = crate::i18n::s().app_name;

    let size = Vec2::new(1180.0, 620.0);
    let viewport = egui::ViewportBuilder::default()
        .with_inner_size([size.x, size.y])
        .with_min_inner_size([900.0, 560.0])
        .with_title(app_name)
        .with_icon(app_icon());
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let result = eframe::run_native(
        app_name,
        options,
        Box::new(move |cc| Ok(Box::new(App::new(cc, hosting)) as Box<dyn eframe::App>)),
    );
    if let Err(err) = result {
        eprintln!("Failed to start window: {err}");
    }
}

fn app_icon() -> egui::IconData {
    // Тот же логотип, что встроен в exe: янтарный круг с тёмной искрой.
    let size = 64usize;
    let mut rgba = vec![0u8; size * size * 4];
    let c = (size - 1) as f32 * 0.5;
    let r_circle = size as f32 * 0.47;
    let r_star = size as f32 * 0.25;
    let a = 0.24 * r_star;
    for y in 0..size {
        for x in 0..size {
            let dx = x as f32 - c;
            let dy = y as f32 - c;
            let dist = (dx * dx + dy * dy).sqrt();
            let idx = (y * size + x) * 4;
            if dist <= r_circle {
                let spark = (dx.abs() / a + dy.abs() / r_star <= 1.0)
                    || (dy.abs() / a + dx.abs() / r_star <= 1.0);
                let (r, g, b) = if spark { (26, 14, 4) } else { (255, 138, 43) };
                rgba[idx] = r;
                rgba[idx + 1] = g;
                rgba[idx + 2] = b;
                rgba[idx + 3] = 255;
            }
        }
    }
    egui::IconData {
        rgba,
        width: size as u32,
        height: size as u32,
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Config {
    server: Option<String>,
    username: Option<String>,
    theme: Option<String>,
    scale: Option<f32>,
    animations: Option<bool>,
    language: Option<String>,
    show_backdrop: Option<bool>,
    hide_address: Option<bool>,
    hide_presence: Option<bool>,
}

fn config_path() -> PathBuf {
    data_dir().join("client.json")
}

fn load_config() -> Config {
    std::fs::read_to_string(config_path())
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save_config(cfg: &Config) {
    if let Some(dir) = config_path().parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Ok(text) = serde_json::to_string_pretty(cfg) {
        let _ = std::fs::write(config_path(), text);
    }
}

fn normalize_addr(input: &str) -> String {
    let addr = input.trim();
    if addr.is_empty() {
        return format!("127.0.0.1:{}", DEFAULT_PORT);
    }
    if addr.contains(':') {
        addr.to_string()
    } else {
        format!("{}:{}", addr, DEFAULT_PORT)
    }
}

const EMOJI_SHEET: &[u8] = include_bytes!("../assets/emoji_sheet.rgba");
const EMOJI_CELL: usize = 96;
const EMOJI_COLS: usize = 8;
const EMOJI_ROWS: usize = 6;

/// Порядок должен совпадать с tools/gen_emoji_sheet.py.
const EMOJIS: [&str; 48] = [
    "😀", "😄", "😁", "😊", "🙂", "😉", "😍", "🤔", "😎", "😢", "😭", "😡", "🤯", "👍",
    "👎", "👏", "🙏", "💪", "🤝", "🔥", "💯", "❤️", "💔", "🎉", "🎁", "☕", "🍕", "🌙",
    "☀️", "⚡", "⭐", "🚀", "✨", "🤗", "😅", "😴", "🤣", "😇", "🤩", "🥳", "😱", "🥺",
    "😬", "🙃", "🧠", "💎", "🎧", "🍺",
];

/// Индекс эмодзи в листе, если с этой позиции начинается один из известных.
fn emoji_at(text: &str, at: usize) -> Option<(usize, usize)> {
    let rest = &text[at..];
    let mut best: Option<(usize, usize)> = None;
    for (i, e) in EMOJIS.iter().enumerate() {
        if rest.starts_with(e) && best.map_or(true, |(_, len)| e.len() > len) {
            best = Some((i, e.len()));
        }
    }
    best
}

fn emoji_uv(idx: usize) -> Rect {
    let sheet_w = (EMOJI_CELL * EMOJI_COLS) as f32;
    let sheet_h = (EMOJI_CELL * EMOJI_ROWS) as f32;
    let col = idx % EMOJI_COLS;
    let row = idx / EMOJI_COLS;
    let cell = EMOJI_CELL as f32;
    Rect::from_min_max(
        egui::pos2(col as f32 * cell / sheet_w, row as f32 * cell / sheet_h),
        egui::pos2(
            (col as f32 + 1.0) * cell / sheet_w,
            (row as f32 + 1.0) * cell / sheet_h,
        ),
    )
}

/// Сообщение состоит только из эмодзи и пробелов?
fn emoji_only(text: &str) -> bool {
    let mut i = 0;
    let mut seen = false;
    while i < text.len() {
        if let Some((_, len)) = emoji_at(text, i) {
            seen = true;
            i += len;
            continue;
        }
        let c = text[i..].chars().next().unwrap();
        if !c.is_whitespace() {
            return false;
        }
        i += c.len_utf8();
    }
    seen
}

fn format_size(size: usize) -> String {
    if size >= 1024 * 1024 {
        format!("{:.1} МБ", size as f32 / (1024.0 * 1024.0))
    } else if size >= 1024 {
        format!("{:.0} КБ", size as f32 / 1024.0)
    } else {
        format!("{} Б", size)
    }
}

/// Простое определение MIME по расширению — для предпросмотра картинок.
fn mime_for(name: &str) -> String {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    let mime = match ext.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        "pdf" => "application/pdf",
        "txt" | "log" | "md" => "text/plain",
        "zip" => "application/zip",
        _ => "application/octet-stream",
    };
    mime.to_string()
}

fn bytes_key(id: u64) -> Id {
    Id::new(("iskra_att_bytes", id))
}
fn tex_key(id: u64) -> Id {
    Id::new(("iskra_att_tex", id))
}
fn progress_key(id: u64) -> Id {
    Id::new(("iskra_att_progress", id))
}

fn clear_attachment_cache(ctx: &Context) {
    let order_id = Id::new("iskra_att_order");
    let order = ctx.data(|d| d.get_temp::<Vec<u64>>(order_id)).unwrap_or_default();
    for id in order {
        ctx.data_mut(|d| {
            d.remove_temp::<Vec<u8>>(bytes_key(id));
            d.remove_temp::<Option<egui::TextureHandle>>(tex_key(id));
            d.remove_temp::<(usize, usize)>(progress_key(id));
        });
    }
    ctx.data_mut(|d| {
        d.remove_temp::<Vec<u64>>(order_id);
    });
}

fn save_generated_file(name: &str, bytes: &[u8]) {
    if let Some(path) = rfd::FileDialog::new().set_file_name(name).save_file() {
        let _ = std::fs::write(path, bytes);
    }
}

/// Текстура картинки-вложения, кешируется по id сообщения.
fn attachment_texture(ctx: &Context, id: u64, bytes: &[u8]) -> Option<egui::TextureHandle> {
    let key = tex_key(id);
    if let Some(tex) = ctx.data(|d| d.get_temp::<Option<egui::TextureHandle>>(key)).flatten() {
        return Some(tex);
    }
    let img = image::load_from_memory(bytes).ok()?;
    let (mut w, mut h) = img.dimensions();
    let img = if w > 1024 || h > 1024 {
        let scaled = img.resize(1024, 1024, image::imageops::FilterType::Lanczos3);
        (w, h) = scaled.dimensions();
        scaled.to_rgba8()
    } else {
        img.to_rgba8()
    };
    let tex = ctx.load_texture(
        "iskra_attachment",
        ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw()),
        TextureOptions::LINEAR,
    );
    ctx.data_mut(|d| d.insert_temp(key, Some(tex.clone())));
    Some(tex)
}

/// Держим в памяти не больше четырёх файлов: старые выгружаем.
fn remember_attachment(ctx: &Context, id: u64) {
    let order_id = Id::new("iskra_att_order");
    let mut order = ctx
        .data(|d| d.get_temp::<Vec<u64>>(order_id))
        .unwrap_or_default();
    if order.contains(&id) {
        return;
    }
    order.push(id);
    loop {
        if order.len() <= 1 {
            break;
        }
        let total: usize = order
            .iter()
            .map(|id| {
                ctx.data(|d| {
                    d.get_temp::<Vec<u8>>(bytes_key(*id))
                        .map(|b| b.len())
                        .unwrap_or(0)
                })
            })
            .sum();
        if order.len() <= 4 && total <= 64 * 1024 * 1024 {
            break;
        }
        let old = order.remove(0);
        ctx.data_mut(|d| {
            d.remove_temp::<Vec<u8>>(bytes_key(old));
            d.remove_temp::<Option<egui::TextureHandle>>(tex_key(old));
            d.remove_temp::<(usize, usize)>(progress_key(old));
        });
    }
    ctx.data_mut(|d| d.insert_temp(order_id, order));
}

/// Текст для строки чата: без эмодзи (в списке они не рисуются) и без
/// лишних пробелов перед знаками препинания.
fn preview_clean(text: &str) -> String {
    let mut clean = String::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        if let Some((_, len)) = emoji_at(text, i) {
            i += len;
            continue;
        }
        let c = text[i..].chars().next().unwrap();
        clean.push(if c == '\n' { ' ' } else { c });
        i += c.len_utf8();
    }
    let mut out = String::with_capacity(clean.len());
    for c in clean.chars() {
        if c == ' ' {
            if out.ends_with(' ') {
                continue;
            }
            out.push(' ');
        } else if matches!(c, ',' | '.' | '!' | '?' | ':' | ';') {
            while out.ends_with(' ') {
                out.pop();
            }
            out.push(c);
        } else {
            out.push(c);
        }
    }
    out.trim().to_string()
}

enum RichItem {
    Text(Arc<egui::Galley>, f32),
    Emoji(usize, f32),
}

struct RichLine {
    items: Vec<RichItem>,
    width: f32,
    height: f32,
}

/// Раскладка текста с эмодзи: обычный текст остаётся текстом,
/// а известные эмодзи рисуются цветными картинками из листа.
fn rich_lines(
    ui: &Ui,
    text: &str,
    font: &FontId,
    color: Color32,
    max_width: f32,
    emoji_size: f32,
) -> (Vec<RichLine>, Vec2) {
    let (space_w, line_h) = ui.fonts(|f| {
        let space = f.layout_no_wrap(" ".to_owned(), font.clone(), color).size().x;
        let sample = f.layout_no_wrap("Ag".to_owned(), font.clone(), color).size().y;
        (space, sample.max(emoji_size))
    });

    let mut lines: Vec<RichLine> = Vec::new();
    let mut line = RichLine {
        items: Vec::new(),
        width: 0.0,
        height: line_h,
    };
    let mut max_w: f32 = 0.0;
    let mut i = 0;
    let mut pending_space = false;

    fn flush(lines: &mut Vec<RichLine>, line: &mut RichLine, max_w: &mut f32, line_h: f32) {
        *max_w = max_w.max(line.width);
        lines.push(RichLine {
            items: std::mem::take(&mut line.items),
            width: line.width,
            height: line.height.max(line_h),
        });
        line.width = 0.0;
        line.height = line_h;
    }

    while i < text.len() {
        let ch = text[i..].chars().next().unwrap();
        if ch == '\n' {
            flush(&mut lines, &mut line, &mut max_w, line_h);
            i += 1;
            pending_space = false;
            continue;
        }
        if ch.is_whitespace() {
            if !line.items.is_empty() {
                pending_space = true;
            }
            i += ch.len_utf8();
            continue;
        }

        if let Some((idx, len)) = emoji_at(text, i) {
            let need = if pending_space { space_w + emoji_size } else { emoji_size };
            if line.width + need > max_width && !line.items.is_empty() {
                flush(&mut lines, &mut line, &mut max_w, line_h);
            } else if pending_space && !line.items.is_empty() {
                line.width += space_w;
            }
            line.items.push(RichItem::Emoji(idx, line.width));
            line.width += emoji_size;
            line.height = line.height.max(emoji_size);
            i += len;
            pending_space = false;
            continue;
        }

        // Слово целиком: так сохраняются нормальные переносы по пробелам.
        let start = i;
        while i < text.len() {
            let c = text[i..].chars().next().unwrap();
            if c.is_whitespace() || emoji_at(text, i).is_some() {
                break;
            }
            i += c.len_utf8();
        }
        let word = &text[start..i];
        let galley = ui.fonts(|f| f.layout_no_wrap(word.to_owned(), font.clone(), color));
        let w = galley.size().x;
        let need = if pending_space { space_w + w } else { w };
        if line.width + need > max_width && !line.items.is_empty() {
            flush(&mut lines, &mut line, &mut max_w, line_h);
        } else if pending_space && !line.items.is_empty() {
            line.width += space_w;
        }
        if w > max_width {
            // Длинный URL или слово без пробелов — переносим внутри.
            if !line.items.is_empty() {
                flush(&mut lines, &mut line, &mut max_w, line_h);
            }
            let wrapped = ui.fonts(|f| f.layout(word.to_owned(), font.clone(), color, max_width));
            let h = wrapped.size().y.max(line_h);
            max_w = max_w.max(wrapped.size().x);
            lines.push(RichLine {
                items: vec![RichItem::Text(wrapped, 0.0)],
                width: max_width,
                height: h,
            });
            pending_space = false;
            continue;
        }
        line.items.push(RichItem::Text(galley, line.width));
        line.width += w;
        line.height = line.height.max(line_h);
        pending_space = false;
    }

    if !line.items.is_empty() || lines.is_empty() {
        flush(&mut lines, &mut line, &mut max_w, line_h);
    }

    let total_h: f32 = lines.iter().map(|l| l.height).sum();
    (lines, Vec2::new(max_w.max(1.0), total_h.max(line_h)))
}

/// Загружает готовый лист цветных эмодзи как текстуру.
fn emoji_texture(ctx: &Context) -> egui::TextureHandle {
    let pixels = EMOJI_SHEET
        .chunks_exact(4)
        .map(|c| Color32::from_rgba_unmultiplied(c[0], c[1], c[2], c[3]))
        .collect();
    ctx.load_texture(
        "iskra_emoji_sheet",
        egui::ColorImage {
            size: [EMOJI_CELL * EMOJI_COLS, EMOJI_CELL * EMOJI_ROWS],
            pixels,
        },
        egui::TextureOptions::LINEAR,
    )
}

pub struct App {
    net: NetClient,
    hosting: bool,
    my_ip: String,
    tailscale: bool,
    cfg: Config,

    login_addr: String,
    login_username: String,
    login_password: String,
    login_name: String,
    register_mode: bool,
    phone_mode: bool,
    login_phone: String,
    login_code: String,
    login_error: Option<String>,
    login_notice: Option<String>,
    connecting: bool,

    me: Option<User>,
    chats: Vec<ChatSummary>,
    selected: Option<u64>,
    messages: HashMap<u64, Vec<Message>>,
    history_loaded: HashSet<u64>,
    has_more: HashMap<u64, bool>,
    older_pending: bool,
    read_by: HashMap<u64, i64>,
    typing_until: HashMap<u64, f64>,
    row_seen: HashMap<u64, f64>,
    unread_total: u32,

    input: String,
    /// Файл, который будет отправлен вместе со следующим сообщением:
    /// метаданные и байты, разбитые на куски при отправке.
    pending_attachment: Option<(FileMeta, Vec<u8>)>,
    focus_input: bool,
    focus_search: bool,
    scroll_bottom: bool,
    search: String,
    show_emoji: bool,
    emoji_open_time: f64,
    emoji_tex: egui::TextureHandle,
    show_profile: bool,
    /// Режим редактирования профиля и черновик новых данных.
    profile_edit: bool,
    profile_name: String,
    profile_password: String,
    show_settings: bool,
    settings_open_time: f64,
    theme_id: String,
    scale: f32,
    animations: bool,
    show_backdrop: bool,
    hide_address: bool,
    hide_presence: bool,
    status: ConnStatus,
    notice: Option<(String, f64)>,
    last_typing: f64,
    time: f64,
    window_title: String,
    positioned: bool,
}

impl App {
    fn new(cc: &eframe::CreationContext<'_>, hosting: bool) -> Self {
        crate::theme::setup(&cc.egui_ctx);
        let cfg = load_config();
        let theme_id = cfg
            .theme
            .clone()
            .filter(|id| crate::theme::theme_exists(id))
            .unwrap_or_else(|| "iskra".to_string());
        let scale = cfg.scale.unwrap_or(1.0).clamp(0.8, 1.4);
        let animations = cfg.animations.unwrap_or(true);
        let show_backdrop = cfg.show_backdrop.unwrap_or(true);
        let hide_address = cfg.hide_address.unwrap_or(false);
        let hide_presence = cfg.hide_presence.unwrap_or(false);
        let lang = cfg
            .language
            .as_deref()
            .and_then(crate::i18n::Lang::from_id)
            .unwrap_or(crate::i18n::Lang::Ru);
        crate::i18n::set(lang);
        crate::theme::apply(&cc.egui_ctx, &theme_id, false);
        crate::theme::set_animation(&cc.egui_ctx, animations);
        cc.egui_ctx.set_zoom_factor(scale);
        let emoji_tex = emoji_texture(&cc.egui_ctx);
        // Текстура нужна и в отрисовке сообщений, где нет доступа к App.
        cc.egui_ctx.data_mut(|d| {
            d.insert_temp(Id::new("iskra_emoji_sheet_tex"), emoji_tex.clone())
        });
        // Индивидуальный фон каждой темы: общий набор текстур на всё приложение.
        for (id, bytes) in [
            ("iskra", include_bytes!("../assets/theme_bg/iskra.jpg").as_slice()),
            ("day", include_bytes!("../assets/theme_bg/day.jpg").as_slice()),
            ("graphite", include_bytes!("../assets/theme_bg/graphite.jpg").as_slice()),
            ("ocean", include_bytes!("../assets/theme_bg/ocean.jpg").as_slice()),
            ("sunset", include_bytes!("../assets/theme_bg/sunset.jpg").as_slice()),
            ("forest", include_bytes!("../assets/theme_bg/forest.jpg").as_slice()),
            ("mint", include_bytes!("../assets/theme_bg/mint.jpg").as_slice()),
            ("cocoa", include_bytes!("../assets/theme_bg/cocoa.jpg").as_slice()),
            ("glass", include_bytes!("../assets/theme_bg/glass.jpg").as_slice()),
            ("neumorph", include_bytes!("../assets/theme_bg/neumorph.jpg").as_slice()),
        ] {
            if let Ok(img) = image::load_from_memory(bytes) {
                let img = img.to_rgba8();
                let [w, h] = [img.width() as usize, img.height() as usize];
                let tex = cc.egui_ctx.load_texture(
                    "iskra_theme_backdrop",
                    ColorImage::from_rgba_unmultiplied([w, h], img.as_raw()),
                    TextureOptions::LINEAR,
                );
                cc.egui_ctx.data_mut(|d| {
                    d.insert_temp(Id::new(("iskra_theme_bg", id)), tex)
                });
            }
        }
        let server = cfg
            .server
            .clone()
            .unwrap_or_else(|| format!("127.0.0.1:{}", DEFAULT_PORT));
        let username = cfg.username.clone().unwrap_or_default();
        let net = NetClient::new(cc.egui_ctx.clone());
        let tailscale_ip = crate::server::tailscale_ip();
        let tailscale = tailscale_ip.is_some();
        let my_ip = tailscale_ip
            .or_else(crate::server::lan_ip)
            .unwrap_or_else(|| "127.0.0.1".to_string());
        let mut app = App {
            net,
            hosting,
            my_ip,
            tailscale,
            cfg,
            login_addr: server,
            login_username: username,
            login_password: String::new(),
            login_name: String::new(),
            register_mode: false,
            phone_mode: false,
            login_phone: String::new(),
            login_code: String::new(),
            login_error: None,
            login_notice: None,
            connecting: false,
            me: None,
            chats: Vec::new(),
            selected: None,
            messages: HashMap::new(),
            history_loaded: HashSet::new(),
            has_more: HashMap::new(),
            older_pending: false,
            read_by: HashMap::new(),
            typing_until: HashMap::new(),
            row_seen: HashMap::new(),
            unread_total: 0,
            input: String::new(),
            pending_attachment: None,
            focus_input: false,
            search: String::new(),
            focus_search: false,
            show_emoji: false,
            emoji_open_time: 0.0,
            emoji_tex,
            show_profile: false,
            profile_edit: false,
            profile_name: String::new(),
            profile_password: String::new(),
            show_settings: false,
            settings_open_time: 0.0,
            theme_id,
            scale,
            animations,
            show_backdrop,
            hide_address,
            hide_presence,
            status: ConnStatus::Offline,
            notice: None,
            scroll_bottom: true,
            last_typing: 0.0,
            time: 0.0,
            window_title: String::new(),
            positioned: false,
        };
        // Временный демо-режим для снимков интерфейса (не влияет на обычный запуск).
        if std::env::var("ISKRA_QA_DEMO").is_ok() {
            let now = crate::protocol::now_ms();
            // Демо-вложения кладём сразу в кеш: сервер в этом режиме не запущен.
            let demo_file = |id: u64, name: &str, mime: &str, b64: &str| {
                let bytes = base64::engine::general_purpose::STANDARD
                    .decode(b64)
                    .unwrap_or_default();
                cc.egui_ctx.data_mut(|d| {
                    d.insert_temp(bytes_key(id), bytes.clone());
                    d.insert_temp(progress_key(id), (bytes.len(), bytes.len()));
                });
                attachment_texture(&cc.egui_ctx, id, &bytes);
                remember_attachment(&cc.egui_ctx, id);
                FileMeta {
                    id,
                    name: name.into(),
                    mime: mime.into(),
                    size: bytes.len(),
                    legacy_data: None,
                }
            };
            let me = User {
                id: 1,
                username: "dima".into(),
                name: "Дима".into(),
                color: 2,
                last_seen: now,
            };
            let peer = User {
                id: 2,
                username: "alisa".into(),
                name: "Алиса".into(),
                color: 5,
                last_seen: now,
            };
            app.me = Some(me);
            app.status = ConnStatus::Online;
            let maks = User {
                id: 3,
                username: "maks".into(),
                name: "Макс".into(),
                color: 1,
                last_seen: now - 3_600_000,
            };
            let team = User {
                id: 4,
                username: "team".into(),
                name: "Команда".into(),
                color: 2,
                last_seen: now - 7_200_000,
            };
            let dima = User {
                id: 5,
                username: "kostya".into(),
                name: "Костя".into(),
                color: 3,
                last_seen: now - 86_400_000,
            };
            app.chats = vec![
                ChatSummary {
                    user: peer.clone(),
                    last_text: "Огонь 🔥, сердце ❤️, ракета 🚀".into(),
                    last_ts: now,
                    last_from: peer.id,
                    unread: 0,
                    online: true,
                },
                ChatSummary {
                    user: maks,
                    last_text: "Или это от сервера зависело".into(),
                    last_ts: now - 5_400_000,
                    last_from: 3,
                    unread: 2,
                    online: false,
                },
                ChatSummary {
                    user: team,
                    last_text: "Встречаемся в пятницу".into(),
                    last_ts: now - 9_000_000,
                    last_from: 4,
                    unread: 5,
                    online: false,
                },
                ChatSummary {
                    user: dima,
                    last_text: "Проверка связи".into(),
                    last_ts: now - 97_200_000,
                    last_from: 1,
                    unread: 0,
                    online: false,
                },
            ];
            app.messages.insert(
                peer.id,
                vec![
                    Message {
                        id: 1,
                        from: peer.id,
                        to: 1,
                        text: "Привет! Как тебе новые эмодзи? 😍🔥✨".into(),
                        ts: now - 90_000,
                        read: true,
                        attachment: None,
                    },
                    Message {
                        id: 2,
                        from: 1,
                        to: peer.id,
                        text: "Теперь они цветные и в сообщениях 🎉".into(),
                        ts: now - 60_000,
                        read: true,
                        attachment: Some(demo_file(
                            9001,
                            "notes.txt",
                            "text/plain",
                            "aGVsbG8gZnJvbSBJc2tyYQ==",
                        )),
                    },
                    Message {
                        id: 3,
                        from: 1,
                        to: peer.id,
                        text: "😀😄😎👍💯❤️🚀".into(),
                        ts: now - 40_000,
                        read: true,
                        attachment: None,
                    },
                    Message {
                        id: 4,
                        from: peer.id,
                        to: 1,
                        text: "Огонь 🔥, сердце ❤️, ракета 🚀".into(),
                        ts: now - 20_000,
                        read: true,
                        attachment: Some(demo_file(
                            9002,
                            "iskra.png",
                            "image/png",
                            "iVBORw0KGgoAAAANSUhEUgAAADAAAAAwCAYAAABXAvmHAAAA40lEQVR4nO2ayw3CMBBEx9NGCuBAixw50WEKcB1BljhFoNh419as/ArY7Hycj5R0vO4HhCHEIcQhxCHEIcSh9wW25+46nxCHI9z3TIEQhxCHXoPPtfGqESEOIQ49hv6qi0eNCHFoPfDKZesUCHEIcWg5rLYeljUixEm9H/UWbubHbZwA7/f7VkFVAkYs/a+YrwJmLtwqKGYC4c5AqLuQlZiepUM9yGg5rNZVK/cLK4FwAvJFPSzrU1gJtLhs7X5hJRBWQD7VxaM+hZVAaAH5Uxuv+oRIIK1fDSZDiEOIw9kL9PIGa9NSzTSATXYAAAAASUVORK5CYII=",
                        )),
                    },
                ],
            );
            app.selected = Some(peer.id);
            app.history_loaded.insert(peer.id);
            if let Ok(theme) = std::env::var("ISKRA_QA_THEME") {
                if crate::theme::theme_exists(&theme) {
                    crate::theme::apply(&cc.egui_ctx, &theme, false);
                    app.theme_id = theme;
                }
            }
            if std::env::var("ISKRA_QA_SETTINGS").is_ok() {
                app.show_settings = true;
            }
            if std::env::var("ISKRA_QA_PROFILE").is_ok() {
                app.show_profile = true;
            }
            if std::env::var("ISKRA_QA_LOGIN_PHONE").is_ok() {
                app.me = None;
                app.phone_mode = true;
                app.login_phone = "+7 999 123-45-67".into();
                app.login_code.clear();
            }
            if std::env::var("ISKRA_QA_PROFILE_EDIT").is_ok() {
                app.show_profile = true;
                app.profile_edit = true;
                app.profile_name = "Дима".into();
            }
        }
        app
    }

    fn me_id(&self) -> u64 {
        self.me.as_ref().map(|u| u.id).unwrap_or(0)
    }

    fn is_typing(&self, user: u64) -> bool {
        self.typing_until
            .get(&user)
            .map(|until| *until > self.time)
            .unwrap_or(false)
    }

    fn any_typing(&self) -> bool {
        self.typing_until.values().any(|until| *until > self.time)
    }

    fn toast(&mut self, text: impl Into<String>) {
        self.notice = Some((text.into(), self.time));
    }

    fn set_title(&mut self, ctx: &Context) {
        let app_name = crate::i18n::s().app_name;
        let title = if self.me.is_some() && self.unread_total > 0 {
            format!(
                "{} · {} {}",
                app_name,
                self.unread_total,
                crate::i18n::s().unread_suffix
            )
        } else {
            app_name.to_string()
        };
        if title != self.window_title {
            self.window_title = title.clone();
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title));
        }
    }

    // ---------------------------------------------------------------- сеть

    fn handle_net(&mut self, ctx: &Context) {
        for event in self.net.poll() {
            match event {
                NetEvent::Status(status) => {
                    self.status = status;
                    if status != ConnStatus::Connecting {
                        self.connecting = false;
                    }
                }
                NetEvent::Notice(text) => {
                    if self.me.is_none() {
                        self.login_error = Some(text.clone());
                        self.connecting = false;
                    }
                    self.toast(text);
                }
                NetEvent::AuthFailed(text) => {
                    self.connecting = false;
                    self.status = ConnStatus::Offline;
                    self.login_error = Some(crate::i18n::server_text(&text));
                }
                NetEvent::Server(msg) => self.on_server(ctx, msg),
            }
        }
    }

    /// Запрашиваем файлы, которые ещё не скачаны. Один запрос на файл.
    fn request_attachments(&mut self, ctx: &Context) {
        if self.status != ConnStatus::Online {
            return;
        }
        for list in self.messages.values() {
            for m in list {
                if let Some(a) = &m.attachment {
                    let progress = progress_key(a.id);
                    let started = ctx.data(|d| {
                        d.get_temp::<(usize, usize)>(progress).is_some()
                            || d.get_temp::<Option<egui::TextureHandle>>(tex_key(a.id)).is_some()
                    });
                    if !started {
                        self.net.send(ClientMsg::DownloadChunk {
                            id: a.id,
                            offset: 0,
                        });
                        ctx.data_mut(|d| d.insert_temp(progress, (0, a.size)));
                    }
                }
            }
        }
    }

    fn on_server(&mut self, ctx: &Context, msg: ServerMsg) {
        match msg {
            ServerMsg::Notice { message } => {
                if self.me.is_none() {
                    self.login_notice = Some(crate::i18n::server_text(&message));
                    self.connecting = false;
                }
                self.toast(message);
            }
            ServerMsg::ProfileUpdated { me } => {
                self.profile_name = me.name.clone();
                self.profile_password.clear();
                self.profile_edit = false;
                self.me = Some(me);
                self.toast(i18n::s().profile_saved);
                ctx.request_repaint();
            }
            ServerMsg::UploadOk { .. } => {}
            ServerMsg::FileChunk {
                id,
                offset,
                total,
                data,
                done,
            } => {
                if let Ok(chunk) = base64::engine::general_purpose::STANDARD.decode(&data) {
                    let start = offset as usize;
                    let end = start + chunk.len();
                    ctx.data_mut(|d| {
                        let bytes = d.get_temp_mut_or_default::<Vec<u8>>(bytes_key(id));
                        if bytes.len() < end {
                            bytes.resize(end, 0);
                        }
                        bytes[start..end].copy_from_slice(&chunk);
                    });
                    let received = ctx
                        .data(|d| d.get_temp::<Vec<u8>>(bytes_key(id)).map(|b| b.len()))
                        .unwrap_or(0);
                    ctx.data_mut(|d| d.insert_temp(progress_key(id), (received, total)));
                    if done {
                        let bytes = ctx
                            .data(|d| d.get_temp::<Vec<u8>>(bytes_key(id)))
                            .unwrap_or_default();
                        attachment_texture(ctx, id, &bytes);
                        remember_attachment(ctx, id);
                    }
                    ctx.request_repaint();
                }
            }
            ServerMsg::AuthOk { me, chats } => {
                self.login_password.clear();
                self.login_error = None;
                self.messages.clear();
                self.history_loaded.clear();
                self.has_more.clear();
                self.read_by.clear();
                self.typing_until.clear();
                self.me = Some(me);
                self.chats = chats;
                self.unread_total = self.chats.iter().map(|c| c.unread).sum();
                let target = self
                    .chats
                    .iter()
                    .find(|c| c.last_ts > 0)
                    .map(|c| c.user.id)
                    .or_else(|| self.chats.first().map(|c| c.user.id));
                self.selected = None;
                if let Some(id) = target {
                    self.open_chat(id);
                }
            }
            ServerMsg::Chats { chats } => {
                self.chats = chats;
                self.unread_total = self.chats.iter().map(|c| c.unread).sum();
                if let Some(sel) = self.selected {
                    if !self.chats.iter().any(|c| c.user.id == sel) {
                        self.selected = None;
                    }
                }
            }
            ServerMsg::Message { msg } => {
                let mine = msg.from == self.me_id();
                let peer = if mine { msg.to } else { msg.from };
                if peer == 0 {
                    return;
                }
                if let Some(list) = self.messages.get_mut(&peer) {
                    if !list.iter().any(|m| m.id == msg.id) {
                        list.push(msg.clone());
                    }
                }
                if self.selected == Some(peer) && !mine {
                    self.send_mark_read(peer);
                }
                if self.selected == Some(peer) {
                    self.scroll_bottom = true;
                }
            }
            ServerMsg::History {
                with,
                messages,
                has_more,
            } => {
                let my_id = self.me_id();
                let mut peer_read = 0;
                for m in &messages {
                    if m.from == my_id && m.read {
                        peer_read = peer_read.max(m.ts);
                    }
                }
                if peer_read > 0 {
                    let entry = self.read_by.entry(with).or_insert(0);
                    *entry = (*entry).max(peer_read);
                }
                if self.older_pending {
                    self.older_pending = false;
                    let list = self.messages.entry(with).or_default();
                    let mut merged = messages;
                    merged.extend(list.drain(..));
                    merged.sort_by_key(|m| m.id);
                    merged.dedup_by_key(|m| m.id);
                    *list = merged;
                } else {
                    self.messages.insert(with, messages);
                }
                self.history_loaded.insert(with);
                self.has_more.insert(with, has_more);
                if self.selected == Some(with) {
                    self.scroll_bottom = true;
                }
            }
            ServerMsg::Typing { from } => {
                self.typing_until.insert(from, self.time + 3.0);
            }
            ServerMsg::Read { by, up_to } => {
                let my_id = self.me_id();
                let entry = self.read_by.entry(by).or_insert(0);
                *entry = (*entry).max(up_to);
                if let Some(list) = self.messages.get_mut(&by) {
                    for m in list.iter_mut() {
                        if m.from == my_id && m.ts <= up_to {
                            m.read = true;
                        }
                    }
                }
            }
            ServerMsg::Presence {
                user_id,
                online,
                last_seen,
            } => {
                if let Some(chat) = self.chats.iter_mut().find(|c| c.user.id == user_id) {
                    chat.online = online;
                    chat.user.last_seen = last_seen;
                }
                if !online {
                    self.typing_until.remove(&user_id);
                }
            }
            ServerMsg::Error { message, fatal } => {
                let message = crate::i18n::server_text(&message);
                if self.me.is_none() {
                    self.login_error = Some(message);
                    self.connecting = false;
                } else if fatal {
                    self.toast(message);
                } else {
                    self.toast(message);
                }
            }
        }
    }

    fn open_chat(&mut self, id: u64) {
        self.selected = Some(id);
        self.show_emoji = false;
        self.focus_input = true;
        self.scroll_bottom = true;
        if !self.history_loaded.contains(&id) {
            self.net.send(ClientMsg::History {
                with: id,
                before_id: None,
                limit: 300,
            });
        }
        self.send_mark_read(id);
    }

    fn send_mark_read(&mut self, peer: u64) {
        if self.status == ConnStatus::Online {
            self.net.send(ClientMsg::MarkRead { with: peer });
        }
        if let Some(chat) = self.chats.iter_mut().find(|c| c.user.id == peer) {
            chat.unread = 0;
        }
        self.unread_total = self.chats.iter().map(|c| c.unread).sum();
    }

    fn send_message(&mut self) {
        let Some(peer) = self.selected else { return };
        let text = self.input.trim().to_string();
        let has_file = self.pending_attachment.is_some();
        if text.is_empty() && !has_file {
            return;
        }
        if self.status != ConnStatus::Online {
            self.toast(i18n::s().no_connection);
            return;
        }
        // Сначала загружаем файл кусками на сервер, затем отправляем сообщение
        // с одними метаданными — история не раздувается base64.
        let attachment = self.pending_attachment.take();
        let mut meta = None;
        if let Some((m, bytes)) = attachment {
            let id = m.id;
            self.net.send(ClientMsg::UploadStart {
                id,
                name: m.name.clone(),
                mime: m.mime.clone(),
                size: m.size,
            });
            let engine = base64::engine::general_purpose::STANDARD;
            for (i, chunk) in bytes.chunks(FILE_CHUNK).enumerate() {
                self.net.send(ClientMsg::UploadChunk {
                    id,
                    offset: (i * FILE_CHUNK) as u64,
                    data: engine.encode(chunk),
                });
            }
            self.net.send(ClientMsg::UploadEnd { id });
            meta = Some(m);
        }
        self.net.send(ClientMsg::SendMessage {
            to: peer,
            text,
            attachment: meta,
        });
        self.input.clear();
        self.last_typing = 0.0;
        self.focus_input = true;
        self.scroll_bottom = true;
    }

    /// Открывает системный диалог выбора файла и готовит вложение.
    fn pick_attachment(&mut self) {
        let Some(path) = rfd::FileDialog::new().pick_file() else {
            return;
        };
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(err) => {
                self.toast(err.to_string());
                return;
            }
        };
        if bytes.len() > MAX_ATTACHMENT_BYTES {
            self.toast(i18n::s().file_too_large);
            return;
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "file".into());
        let mime = mime_for(&name);
        let id = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos() as u64;
        self.pending_attachment = Some((
            FileMeta {
                id,
                name,
                mime,
                size: bytes.len(),
                legacy_data: None,
            },
            bytes,
        ));
        self.focus_input = true;
    }

    fn request_sms_code(&mut self) {
        let phone = self.login_phone.trim().to_string();
        if phone.chars().filter(|c| c.is_ascii_digit()).count() < 10 {
            self.login_error = Some(i18n::s().err_phone_invalid.to_string());
            return;
        }
        self.login_error = None;
        self.login_notice = None;
        self.net.connect_with_first(
            normalize_addr(&self.login_addr),
            ClientMsg::RequestCode { phone },
        );
        self.connecting = true;
    }

    fn verify_phone(&mut self) {
        let phone = self.login_phone.trim().to_string();
        let code = self.login_code.trim().to_string();
        if code.len() < 4 {
            self.login_error = Some(i18n::s().err_code_invalid.to_string());
            return;
        }
        self.login_error = None;
        self.net.connect_with_first(
            normalize_addr(&self.login_addr),
            ClientMsg::VerifyCode { phone, code },
        );
        self.connecting = true;
    }

    fn submit_login(&mut self) {
        if self.connecting {
            return;
        }
        let username = self.login_username.trim().to_lowercase();
        let password = self.login_password.clone();
        let name = self.login_name.trim().to_string();
        if username.is_empty() {
            self.login_error = Some(i18n::s().err_username_required.into());
            return;
        }
        if password.is_empty() {
            self.login_error = Some(i18n::s().err_password_required.into());
            return;
        }
        if self.register_mode {
            if !(3..=24).contains(&username.chars().count())
                || !username
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.')
            {
                self.login_error =
                    Some(i18n::s().err_username_format.into());
                return;
            }
            if password.chars().count() < 4 {
                self.login_error = Some(i18n::s().err_password_short.into());
                return;
            }
        }
        let addr = normalize_addr(&self.login_addr);
        self.login_addr = addr.clone();
        let auth = if self.register_mode {
            Auth::Register {
                username: username.clone(),
                name,
                password,
            }
        } else {
            Auth::Login {
                username: username.clone(),
                password,
            }
        };
        self.net.connect(addr.clone(), auth);
        self.connecting = true;
        self.login_error = None;
        self.cfg.server = Some(addr);
        self.cfg.username = Some(username);
        save_config(&self.cfg);
    }

    fn logout(&mut self) {
        self.net.disconnect();
        self.me = None;
        self.chats.clear();
        self.messages.clear();
        self.history_loaded.clear();
        self.has_more.clear();
        self.selected = None;
        self.input.clear();
        self.unread_total = 0;
        self.show_profile = false;
        self.show_emoji = false;
        self.status = ConnStatus::Offline;
        self.login_password.clear();
    }

    // -------------------------------------------------------------- экраны

    fn login_ui(&mut self, ctx: &Context) {
        let hosting = self.hosting;
        let my_ip = self.my_ip.clone();
        let my_tailscale = self.tailscale;
        let port = DEFAULT_PORT;
        let status = self.status;
        let mut submit = false;
        let mut request_code = false;
        let mut verify_code = false;

        CentralPanel::default()
            .frame(Frame::none().fill(pal().bg))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let painter = ui.painter();
                painter.circle_filled(
                    egui::pos2(
                        rect.left() + rect.width() * 0.15,
                        rect.top() + rect.height() * 0.08,
                    ),
                    rect.width() * 0.30,
                    glow(),
                );
                painter.circle_filled(
                    egui::pos2(
                        rect.right() - rect.width() * 0.08,
                        rect.bottom() - rect.height() * 0.02,
                    ),
                    rect.width() * 0.24,
                    glow_soft(),
                );
                backdrop(painter, rect, self.show_backdrop);

                ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        let top = ((ui.available_height() - 575.0) * 0.5).max(6.0);
                        ui.add_space(top);
                        ui.vertical_centered(|ui| {
                            Frame::none()
                                .fill(pal().panel)
                                .rounding(22.0)
                                .stroke(Stroke::new(1.0_f32, pal().line))
                                .shadow(egui::epaint::Shadow {
                                    offset: Vec2::new(0.0, 18.0),
                                    blur: 44.0,
                                    spread: 0.0,
                                    color: Color32::from_black_alpha(120),
                                })
                                .inner_margin(Margin::same(26.0))
                                .show(ui, |ui| {
                                    ui.set_width(352.0);
                                    ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                                    ui.vertical_centered(|ui| {
                                        let (logo_rect, _) = ui.allocate_exact_size(
                                            Vec2::new(64.0, 64.0),
                                            Sense::hover(),
                                        );
                                        ui.painter()
                                            .circle_filled(logo_rect.center(), 32.0, pal().accent);
                                        spark(
                                            ui.painter(),
                                            logo_rect.center(),
                                            17.0,
                                            pal().on_accent,
                                        );
                                        ui.add_space(13.0);
                                        ui.label(
                                            RichText::new(i18n::s().app_name)
                                                .font(FontId::new(32.0, heavy()))
                                                .color(pal().text),
                                        );
                                        ui.add_space(1.0);
                                        ui.label(
                                            RichText::new(i18n::s().tagline)
                                                .size(12.5)
                                                .color(pal().text_dim),
                                        );
                                    });
                                    ui.add_space(22.0);

                                    field(
                                        ui,
                                        i18n::s().label_server,
                                        &mut self.login_addr,
                                        "127.0.0.1:8787",
                                        false,
                                    );
                                    if self.phone_mode {
                                        field(
                                            ui,
                                            i18n::s().phone_label,
                                            &mut self.login_phone,
                                            i18n::s().phone_hint,
                                            false,
                                        );
                                        field(
                                            ui,
                                            i18n::s().code_label,
                                            &mut self.login_code,
                                            i18n::s().code_hint,
                                            false,
                                        );
                                        ui.horizontal(|ui| {
                                            let total = ui.available_width();
                                            let first = (total - 8.0) * 0.58;
                                            let second = (total - 8.0) * 0.42;
                                            if primary_button_w(
                                                ui,
                                                i18n::s().send_code,
                                                first,
                                                38.0,
                                                !self.connecting,
                                            )
                                            .clicked()
                                            {
                                                request_code = true;
                                            }
                                            ui.add_space(8.0);
                                            if primary_button_w(
                                                ui,
                                                i18n::s().sign_in,
                                                second,
                                                38.0,
                                                !self.connecting,
                                            )
                                            .clicked()
                                            {
                                                verify_code = true;
                                            }
                                        });
                                    } else {
                                        field(
                                            ui,
                                            i18n::s().label_username,
                                            &mut self.login_username,
                                            i18n::s().hint_user,
                                            false,
                                        );
                                        if self.register_mode {
                                            field(
                                                ui,
                                                i18n::s().label_your_name,
                                                &mut self.login_name,
                                                i18n::s().hint_name,
                                                false,
                                            );
                                        }
                                        field(
                                            ui,
                                            i18n::s().label_password,
                                            &mut self.login_password,
                                            i18n::s().hint_password,
                                            true,
                                        );
                                    }

                                    if let Some(err) = &self.login_error {
                                        ui.add_space(2.0);
                                        ui.label(
                                            RichText::new(err).size(12.5).color(pal().danger),
                                        );
                                    }
                                    if let Some(note) = &self.login_notice {
                                        ui.add_space(2.0);
                                        ui.label(
                                            RichText::new(note).size(12.0).color(pal().online),
                                        );
                                    }
                                    if !self.phone_mode {
                                    ui.add_space(6.0);

                                    let label = if self.connecting {
                                        i18n::s().connecting
                                    } else if self.register_mode {
                                        i18n::s().create_account
                                    } else {
                                        i18n::s().sign_in
                                    };
                                    if primary_button(ui, label, 46.0, !self.connecting).clicked()
                                    {
                                        submit = true;
                                    }

                                    ui.add_space(12.0);
                                    ui.vertical_centered(|ui| {
                                        let prompt = if self.register_mode {
                                            i18n::s().have_account
                                        } else {
                                            i18n::s().no_account
                                        };
                                        let prompt_font =
                                            FontId::new(12.5, FontFamily::Proportional);
                                        let link_font = FontId::new(13.0, bold());
                                        let prompt_w = ui
                                            .painter()
                                            .layout_no_wrap(
                                                prompt.to_owned(),
                                                prompt_font.clone(),
                                                pal().text_dim,
                                            )
                                            .size()
                                            .x;
                                        let link_w = ui
                                            .painter()
                                            .layout_no_wrap(
                                                i18n::s().switch_mode.to_owned(),
                                                link_font.clone(),
                                                pal().accent,
                                            )
                                            .size()
                                            .x;
                                        let gap = 7.0;
                                        let (row, resp) = ui.allocate_exact_size(
                                            Vec2::new(prompt_w + gap + link_w, 22.0),
                                            Sense::click(),
                                        );
                                        let painter = ui.painter();
                                        painter.text(
                                            egui::pos2(row.left(), row.center().y),
                                            Align2::LEFT_CENTER,
                                            prompt,
                                            prompt_font,
                                            pal().text_dim,
                                        );
                                        painter.text(
                                            egui::pos2(row.left() + prompt_w + gap, row.center().y),
                                            Align2::LEFT_CENTER,
                                            i18n::s().switch_mode,
                                            link_font,
                                            if resp.hovered() {
                                                pal().accent_hover
                                            } else {
                                                pal().accent
                                            },
                                        );
                                        if resp
                                            .on_hover_cursor(CursorIcon::PointingHand)
                                            .clicked()
                                        {
                                            self.register_mode = !self.register_mode;
                                            self.login_error = None;
                                        }
                                    });
                                    }

                                    ui.add_space(12.0);
                                    ui.vertical_centered(|ui| {
                                        let label = if self.phone_mode {
                                            i18n::s().password_login
                                        } else {
                                            i18n::s().phone_login
                                        };
                                        if ui
                                            .add(
                                                egui::Button::new(
                                                    RichText::new(label)
                                                        .size(12.5)
                                                        .color(pal().accent),
                                                )
                                                .frame(false),
                                            )
                                            .clicked()
                                        {
                                            self.phone_mode = !self.phone_mode;
                                            self.login_error = None;
                                            self.login_notice = None;
                                        }
                                    });
                                });
                        });

                        ui.add_space(10.0);
                        ui.vertical_centered(|ui| {
                            if hosting {
                                status_pill(
                                    ui,
                                    pal().online,
                                    &format!("{} · {}:{}", i18n::s().server_running, my_ip, port),
                                );
                                if my_tailscale {
                                    ui.add_space(3.0);
                                    ui.label(
                                        RichText::new(i18n::s().tailscale_hint)
                                            .size(11.0)
                                            .color(pal().accent),
                                    );
                                }
                                ui.add_space(5.0);
                                ui.label(
                                    RichText::new(
                                        i18n::s().friends_connect,
                                    )
                                    .size(11.5)
                                    .color(pal().text_muted),
                                );
                            } else if status == ConnStatus::Offline {
                                status_pill(ui, pal().warn, i18n::s().waiting);
                            } else {
                                status_pill(ui, pal().online, i18n::s().connected);
                            }
                        });
                        ui.add_space(26.0);
                    });

                if ui.input(|i| i.key_pressed(Key::Enter)) {
                    if self.phone_mode {
                        verify_code = true;
                    } else {
                        submit = true;
                    }
                }

                // Настройки доступны и до входа: тему можно выбрать сразу.
                let gear_center = egui::pos2(rect.right() - 38.0, rect.top() + 38.0);
                let gear_rect =
                    Rect::from_center_size(gear_center, Vec2::new(40.0, 40.0));
                let gear_resp = ui
                    .interact(gear_rect, Id::new("login_settings"), Sense::click())
                    .on_hover_cursor(CursorIcon::PointingHand);
                if gear_resp.hovered() {
                    ui.painter().circle_filled(gear_center, 18.0, pal().hover);
                }
                gear_icon(
                    ui.painter(),
                    gear_center,
                    9.0,
                    if gear_resp.hovered() {
                        pal().text
                    } else {
                        pal().text_muted
                    },
                );
                if gear_resp.clicked() {
                    self.show_settings = true;
                }
            });
            });

        if request_code {
            self.request_sms_code();
        }
        if verify_code {
            self.verify_phone();
        }
        if submit {
            self.submit_login();
        }
    }

    fn main_ui(&mut self, ctx: &Context) {
        egui::SidePanel::left("sidebar")
            .exact_width(320.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(Frame::none().fill(pal().sidebar))
            .show(ctx, |ui| self.sidebar(ui));

        if self.selected.is_some() {
            egui::TopBottomPanel::bottom("composer")
                .exact_height(84.0)
                .show_separator_line(false)
                .frame(Frame::none().fill(pal().bg))
                .show(ctx, |ui| self.composer(ui));
        }

        CentralPanel::default()
            .frame(Frame::none().fill(pal().bg))
            .show(ctx, |ui| {
                if self.selected.is_none() {
                    self.empty_state(ui);
                } else {
                    self.chat_panel(ui);
                }
            });

        self.emoji_popup(ctx);
        self.show_toast(ctx);
    }

    fn sidebar(&mut self, ui: &mut Ui) {
        // Шапка: меню профиля, логотип и шестерёнка настроек.
        let (head, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), 72.0),
            Sense::hover(),
        );
        let painter = ui.painter();
        let menu_c = egui::pos2(head.left() + 34.0, head.center().y);
        menu_icon(painter, menu_c, 10.0, pal().text_dim);
        spark(
            painter,
            egui::pos2(head.left() + 70.0, head.center().y),
            11.0,
            pal().accent,
        );
        painter.text(
            egui::pos2(head.left() + 88.0, head.center().y),
            Align2::LEFT_CENTER,
            i18n::s().app_name,
            FontId::new(19.5, heavy()),
            pal().text,
        );
        let gear_c = egui::pos2(head.right() - 34.0, head.center().y);
        gear_icon(
            painter,
            gear_c,
            9.0,
            if self.show_settings {
                pal().accent
            } else {
                pal().text_muted
            },
        );
        if header_button(ui, "side_menu", menu_c) {
            self.show_profile = !self.show_profile;
        }
        if header_button(ui, "side_settings", gear_c) {
            self.show_settings = !self.show_settings;
        }

        if self.show_profile {
            self.profile_panel(ui);
            return;
        }

        ui.add_space(2.0);
        self.search_box(ui);
        ui.add_space(8.0);

        let list_height = (ui.available_height() - 82.0).max(80.0);
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .max_height(list_height)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                let query = self.search.trim().to_lowercase();
                let mut open: Option<u64> = None;
                let visible: Vec<ChatSummary> = self
                    .chats
                    .iter()
                    .filter(|chat| {
                        query.is_empty()
                            || chat.user.name.to_lowercase().contains(&query)
                            || chat.user.username.to_lowercase().contains(&query)
                    })
                    .cloned()
                    .collect();
                let now = self.time;
                for (idx, chat) in visible.iter().enumerate() {
                    // Новые строки проявляются и чуть выезжают слева, каскадом.
                    let seen = *self
                        .row_seen
                        .entry(chat.user.id)
                        .or_insert(now + (idx.min(12) as f64) * 0.018);
                    let appear = if self.animations {
                        let a = ease_out(((now - seen) / 0.22) as f32);
                        if a < 1.0 {
                            ui.ctx().request_repaint();
                        }
                        a
                    } else {
                        1.0
                    };
                    if chat_row(
                        ui,
                        chat,
                        self.selected == Some(chat.user.id),
                        self.me_id(),
                        self.is_typing(chat.user.id),
                        appear,
                    ) {
                        open = Some(chat.user.id);
                    }
                }
                if let Some(id) = open {
                    self.open_chat(id);
                }
                if self.chats.is_empty() {
                    ui.add_space(24.0);
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new(i18n::s().no_contacts)
                                .size(13.0)
                                .color(pal().text_muted),
                        );
                    });
                }
                ui.add_space(8.0);
            });

        self.user_card(ui);
    }

    fn search_box(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            let width = (ui.available_width() - 24.0).max(80.0);
            let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 40.0), Sense::hover());
            ui.painter().rect_filled(rect, 20.0, pal().field);
            search_icon(
                ui.painter(),
                egui::pos2(rect.left() + 20.0, rect.center().y),
                7.0,
                pal().text_dim,
            );
            let text_rect = Rect::from_min_max(
                egui::pos2(rect.left() + 40.0, rect.top() + 8.0),
                egui::pos2(rect.right() - 14.0, rect.bottom() - 8.0),
            );
            let search_resp = ui.put(
                text_rect,
                TextEdit::singleline(&mut self.search)
                    .frame(false)
                    .hint_text(RichText::new(i18n::s().search).size(14.5).color(pal().text_dim))
                    .desired_width(f32::INFINITY)
                    .text_color(pal().text)
                    .font(FontId::new(14.5, FontFamily::Proportional))
                    .margin(Margin::ZERO),
            );
            if self.focus_search {
                search_resp.request_focus();
                self.focus_search = false;
            }
        });
    }

    fn user_card(&mut self, ui: &mut Ui) {
        ui.add_space(6.0);
        let (row, _) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), 62.0),
            Sense::hover(),
        );
        let rect = Rect::from_min_max(
            egui::pos2(row.left() + 12.0, row.top()),
            egui::pos2(row.right() - 12.0, row.bottom() - 6.0),
        );
        let painter = ui.painter();
        soft_surface(painter, rect, 16.0);
        painter.rect_filled(rect, 16.0, pal().field);

        let (status_text, status_color) = match self.status {
            ConnStatus::Online if self.hide_presence => ("—", pal().text_muted),
            ConnStatus::Online => (i18n::s().connected, pal().online),
            ConnStatus::Connecting => (i18n::s().connecting_lower, pal().warn),
            ConnStatus::Offline => (i18n::s().offline, pal().danger),
        };
        painter.circle_filled(
            egui::pos2(rect.left() + 20.0, rect.center().y),
            4.0,
            status_color,
        );
        painter.text(
            egui::pos2(rect.left() + 34.0, rect.center().y - 10.0),
            Align2::LEFT_CENTER,
            status_text,
            FontId::new(13.0, bold()),
            pal().text_dim,
        );

        let addr = if self.hosting {
            format!(
                "{}{}:{}",
                if self.tailscale { "Tailscale · " } else { "" },
                self.my_ip,
                DEFAULT_PORT
            )
        } else {
            self.login_addr.clone()
        };
        if !self.hide_address {
            let addr = elide(
                ui,
                &addr,
                FontId::new(11.5, FontFamily::Proportional),
                rect.width() - 48.0,
            );
            painter.text(
                egui::pos2(rect.left() + 34.0, rect.center().y + 10.0),
                Align2::LEFT_CENTER,
                addr,
                FontId::new(11.5, FontFamily::Proportional),
                pal().text_muted,
            );
        }
    }

    fn empty_state(&mut self, ui: &mut Ui) {
        let rect = ui.available_rect_before_wrap();
        let painter = ui.painter();
        backdrop(painter, rect, self.show_backdrop);
        let center = rect.center() - Vec2::new(0.0, 24.0);
        painter.circle_filled(center, 48.0, pal().accent);
        spark(painter, center, 20.0, pal().on_accent);
        painter.text(
            center + Vec2::new(0.0, 76.0),
            Align2::CENTER_CENTER,
            i18n::s().choose_chat,
            FontId::new(17.5, heavy()),
            pal().text,
        );
        painter.text(
            center + Vec2::new(0.0, 100.0),
            Align2::CENTER_CENTER,
            i18n::s().contacts_hint,
            FontId::new(13.0, FontFamily::Proportional),
            pal().text_muted,
        );
    }

    fn chat_panel(&mut self, ui: &mut Ui) {
        let Some(peer_id) = self.selected else { return };
        let Some(chat) = self.chats.iter().find(|c| c.user.id == peer_id).cloned() else {
            return;
        };
        let typing = self.is_typing(peer_id);

        backdrop(ui.painter(), ui.max_rect(), self.show_backdrop);

        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 72.0), Sense::hover());
        let painter = ui.painter();
        painter.rect_filled(rect, 0.0, pal().panel);
        let avatar_center = egui::pos2(rect.left() + 34.0, rect.center().y);
        avatar(
            painter,
            avatar_center,
            22.0,
            &chat.user.name,
            chat.user.color,
            Some(chat.online),
        );
        let name = elide(
            ui,
            &chat.user.name,
            FontId::new(16.5, bold()),
            width - 84.0,
        );
        painter.text(
            egui::pos2(avatar_center.x + 32.0, rect.center().y - 10.0),
            Align2::LEFT_CENTER,
            name,
            FontId::new(16.5, bold()),
            pal().text,
        );
        let (status_text, status_color) = if typing {
            (i18n::s().typing.to_string(), pal().accent)
        } else if self.status != ConnStatus::Online {
            (i18n::s().offline.to_string(), pal().danger)
        } else if chat.online {
            (i18n::s().online.to_string(), pal().online)
        } else {
            (timefmt::last_seen(chat.user.last_seen), pal().text_muted)
        };
        painter.text(
            egui::pos2(avatar_center.x + 32.0, rect.center().y + 10.0),
            Align2::LEFT_CENTER,
            status_text,
            FontId::new(12.5, FontFamily::Proportional),
            status_color,
        );

        // Единственная кнопка в шапке — поиск по чатам.
        let search_c = egui::pos2(rect.right() - 34.0, rect.center().y);
        search_icon(painter, search_c, 8.5, pal().text_dim);
        if header_button(ui, "chat_search", search_c) {
            self.focus_search = true;
        }

        let my_id = self.me_id();
        let read_up = self.read_by.get(&peer_id).copied().unwrap_or(0);
        let has_more = self.has_more.get(&peer_id).copied().unwrap_or(false);
        let mut load_older = false;
        let mut load_older_id = None;

        let out = ScrollArea::vertical()
            .id_salt(("chat", peer_id))
            .auto_shrink([false, false])
            .animated(false)
            .stick_to_bottom(true)
            .show(ui, |ui| {
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    ui.add_space(16.0);
                    ui.vertical(|ui| {
                        ui.set_width((ui.available_width() - 16.0).max(120.0));
                        let msgs = self.messages.get(&peer_id).cloned().unwrap_or_default();
                        if msgs.is_empty() {
                            ui.add_space(40.0);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new(i18n::s().empty_chat)
                                        .size(13.0)
                                        .color(pal().text_muted),
                                );
                                ui.label(
                                    RichText::new(
                                        i18n::s().write_first.replace("{}", &chat.user.username),
                                    )
                                    .size(12.0)
                                    .color(pal().text_muted),
                                );
                            });
                        } else {
                            if has_more {
                                let first_id = msgs.first().map(|m| m.id);
                                let mut clicked = false;
                                ui.vertical_centered(|ui| {
                                    if link_button(ui, i18n::s().show_older, pal().accent).clicked() {
                                        clicked = true;
                                    }
                                });
                                ui.add_space(6.0);
                                if clicked {
                                    load_older = true;
                                    load_older_id = first_id;
                                }
                            }
                            paint_messages(ui, &msgs, my_id, read_up);
                        }
                        ui.add_space(10.0);
                    });
                });
            });

        // Прокручиваем вниз сразу и без анимации, когда открываем чат
        // или получаем новое сообщение.
        if self.scroll_bottom {
            let max_offset = (out.content_size.y - out.inner_rect.height()).max(0.0);
            if out.state.offset.y < max_offset - 0.5 {
                let mut state = out.state;
                state.offset.y = max_offset;
                state.store(ui.ctx(), out.id);
                ui.ctx().request_repaint();
            } else {
                self.scroll_bottom = false;
            }
        }

        if load_older {
            if self.status == ConnStatus::Online {
                self.older_pending = true;
                self.net.send(ClientMsg::History {
                    with: peer_id,
                    before_id: load_older_id,
                    limit: 200,
                });
            }
        }
    }

    fn composer(&mut self, ui: &mut Ui) {
        ui.add_space(10.0);
        let width = ui.available_width();
        let (row, _) = ui.allocate_exact_size(Vec2::new(width, 66.0), Sense::hover());

        let mut toggle_emoji = false;
        let mut do_send = false;

        let send_c = egui::pos2(row.right() - 40.0, row.center().y);
        let input_rect = Rect::from_min_max(
            egui::pos2(row.left() + 22.0, row.center().y - 27.0),
            egui::pos2(row.right() - 22.0 - 52.0 - 12.0, row.center().y + 27.0),
        );
        let emoji_c = egui::pos2(input_rect.left() + 28.0, input_rect.center().y);
        let clip_c = egui::pos2(input_rect.right() - 26.0, input_rect.center().y);
        let clear_c = egui::pos2(input_rect.right() - 52.0, input_rect.center().y);
        let has_file = self.pending_attachment.is_some();
        let mut toggle_attach = false;
        let mut clear_attach = false;

        {
            let painter = ui.painter();
            soft_surface(painter, input_rect, 27.0);
            painter.rect_filled(input_rect, 27.0, pal().field);
            smile_icon(
                painter,
                emoji_c,
                10.0,
                if self.show_emoji { pal().accent } else { pal().text_dim },
            );
            clip_icon(
                painter,
                clip_c,
                10.0,
                if has_file { pal().accent } else { pal().text_dim },
            );
            if has_file {
                let x = clear_c;
                painter.line_segment(
                    [
                        x + Vec2::new(-3.0, -3.0),
                        x + Vec2::new(3.0, 3.0),
                    ],
                    Stroke::new(1.8_f32, pal().text_dim),
                );
                painter.line_segment(
                    [
                        x + Vec2::new(3.0, -3.0),
                        x + Vec2::new(-3.0, 3.0),
                    ],
                    Stroke::new(1.8_f32, pal().text_dim),
                );
            }
            let active = !self.input.trim().is_empty() || has_file;
            let hover = ui.rect_contains_pointer(Rect::from_center_size(
                send_c,
                Vec2::splat(52.0),
            ));
            let hover_t = anim_bool(
                ui.ctx(),
                Id::new("send_button_hover"),
                hover && active,
                0.12,
            );
            if active {
                // Янтарная «искра» на месте кнопки отправки.
                let r = 26.0 + 1.0 * hover_t;
                painter.circle_filled(
                    send_c,
                    r,
                    mix(pal().accent, pal().accent_hover, hover_t),
                );
                plane(painter, send_c + Vec2::new(1.0, 0.0), 19.0, pal().on_accent);
            } else {
                // Пустая кнопка остаётся янтарной, но приглушённой — как в макете.
                let idle = mix(pal().field, pal().accent, if hover { 0.32 } else { 0.20 });
                painter.circle_filled(send_c, 26.0, idle);
                plane(painter, send_c, 19.0, mix(pal().text_muted, pal().accent, 0.45));
            }
        }

        if header_button(ui, "emoji_toggle", emoji_c) {
            toggle_emoji = true;
        }
        ui.interact(
            Rect::from_center_size(clip_c, Vec2::splat(38.0)),
            Id::new("attach_hint"),
            Sense::hover(),
        )
        .on_hover_text(i18n::s().attach_file);
        if header_button(ui, "attach_toggle", clip_c) {
            toggle_attach = true;
        }
        if has_file && header_button(ui, "attach_clear", clear_c) {
            clear_attach = true;
        }

        let text_right = input_rect.right() - if has_file { 68.0 } else { 42.0 };
        let text_area = Rect::from_min_max(
            egui::pos2(input_rect.left() + 50.0, input_rect.top() + 9.0),
            egui::pos2(text_right, input_rect.bottom() - 9.0),
        );
        let hint = if let Some((att, _)) = &self.pending_attachment {
            format!(
                "{}: {} · {}",
                i18n::s().file_label,
                att.name,
                i18n::s().message_hint
            )
        } else {
            i18n::s().message_hint.to_string()
        };
        let input_response = ui.put(
            text_area,
            TextEdit::multiline(&mut self.input)
                .frame(false)
                .hint_text(RichText::new(hint).size(15.0).color(pal().text_dim))
                .desired_width(f32::INFINITY)
                .text_color(pal().text)
                .font(FontId::new(15.0, FontFamily::Proportional))
                .margin(Margin::ZERO),
        );
        let typed = input_response.changed();

        if ui
            .interact(
                Rect::from_center_size(send_c, Vec2::splat(52.0)),
                Id::new("send_button"),
                Sense::click(),
            )
            .on_hover_cursor(CursorIcon::PointingHand)
            .clicked()
        {
            do_send = true;
        }

        if self.focus_input {
            input_response.request_focus();
            self.focus_input = false;
        }

        let (enter, shift) = ui.input(|i| (i.key_pressed(Key::Enter), i.modifiers.shift));
        if enter && !shift && input_response.has_focus() {
            do_send = true;
        }

        if toggle_emoji {
            self.show_emoji = !self.show_emoji;
            if self.show_emoji {
                self.emoji_open_time = self.time;
            }
        }
        if clear_attach {
            self.pending_attachment = None;
        }
        if toggle_attach {
            self.show_emoji = false;
            self.pick_attachment();
            input_response.request_focus();
        }
        if do_send {
            self.send_message();
            input_response.request_focus();
            self.show_emoji = false;
        } else if typed {
            if !self.input.is_empty()
                && self.time - self.last_typing > 2.0
                && self.status == ConnStatus::Online
            {
                if let Some(peer) = self.selected {
                    self.net.send(ClientMsg::Typing { to: peer });
                }
                self.last_typing = self.time;
            }
        }
    }

    fn emoji_popup(&mut self, ctx: &Context) {
        if !self.show_emoji {
            return;
        }
        let mut insert: Option<&str> = None;
        // Не даём клику, открывшему панель, сразу вставить эмодзи.
        let allow_click = self.time - self.emoji_open_time > 0.15;
        let appear = if animations_on() {
            ease_out(((self.time - self.emoji_open_time) / 0.16) as f32)
        } else {
            1.0
        };
        if appear < 1.0 {
            ctx.request_repaint();
        }
        let tex_id = self.emoji_tex.id();

        egui::Area::new(Id::new("emoji_picker"))
            .order(egui::Order::Foreground)
            .anchor(
                Align2::RIGHT_BOTTOM,
                Vec2::new(-20.0, -102.0 + (1.0 - appear) * 12.0),
            )
            .show(ctx, |ui| {
                Frame::none()
                    .fill(pal().panel)
                    .rounding(16.0)
                    .stroke(Stroke::new(1.0_f32, pal().line))
                    .shadow(egui::epaint::Shadow {
                        offset: Vec2::new(0.0, 12.0),
                        blur: 30.0,
                        spread: 0.0,
                        color: Color32::from_black_alpha(150),
                    })
                    .inner_margin(Margin::same(10.0))
                    .show(ui, |ui| {
                        ui.set_opacity(appear);
                        // Жёсткая ширина и размеры ячеек: панель не меняет размер
                        // между кадрами и не «дёргается» при наведении.
                        ui.set_width(341.0);
                        egui::Grid::new("emoji_grid")
                            .spacing(Vec2::new(3.0, 3.0))
                            .min_col_width(40.0)
                            .min_row_height(40.0)
                            .show(ui, |ui| {
                                for (i, emoji) in EMOJIS.iter().enumerate() {
                                    let (cell, resp) = ui
                                        .allocate_exact_size(Vec2::new(40.0, 40.0), Sense::click());
                                    let hovered = resp.hovered();
                                    if hovered {
                                        ui.painter().rect_filled(
                                            cell.shrink(1.0),
                                            10.0,
                                            veil(),
                                        );
                                    }
                                    let uv = emoji_uv(i);
                                    let image = Rect::from_center_size(
                                        cell.center(),
                                        Vec2::new(34.0, 34.0),
                                    );
                                    ui.painter()
                                        .image(tex_id, image, uv, Color32::WHITE);
                                    if allow_click
                                        && resp
                                            .on_hover_cursor(CursorIcon::PointingHand)
                                            .clicked()
                                    {
                                        insert = Some(emoji);
                                    }
                                    if i % EMOJI_COLS == EMOJI_COLS - 1 {
                                        ui.end_row();
                                    }
                                }
                            });
                    });
            });

        if let Some(emoji) = insert {
            self.input.push_str(emoji);
            self.focus_input = true;
        }
        // Панель закрывается только кнопкой смайлика или Esc — так она не
        // мигает и не «дёргается» при случайных нажатиях мыши.
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            self.show_emoji = false;
        }
    }

    /// Профиль внутри сайдбара: чат остаётся видимым справа.
    fn profile_panel(&mut self, ui: &mut Ui) {
        ui.add_space(12.0);
        let my_ip = self.my_ip.clone();
        let my_tailscale = self.tailscale;
        let hosting = self.hosting;
        let hide_address = self.hide_address;
        let mut back = false;
        let mut logout = false;
        let mut start_edit = false;
        let mut save_profile = false;
        let mut cancel_edit = false;
        Frame::none()
            .inner_margin(Margin::symmetric(12.0, 0.0))
            .show(ui, |ui| {
        section_label(ui, i18n::s().profile, pal().text_muted);
        ui.add_space(8.0);
        if soft_button(ui, i18n::s().back_label, 36.0).clicked() {
            back = true;
        }
        ui.add_space(10.0);
        if let Some(me) = self.me.clone() {
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::new(54.0, 54.0), Sense::hover());
                avatar(ui.painter(), rect.center(), 27.0, &me.name, me.color, None);
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new(&me.name)
                            .font(FontId::new(16.0, bold()))
                            .color(pal().text),
                    );
                    ui.label(
                        RichText::new(format!("@{}", me.username))
                            .size(12.5)
                            .color(pal().text_dim),
                    );
                });
            });
            ui.add_space(14.0);
            info_row(ui, i18n::s().id_label, &me.id.to_string());
            info_row(ui, i18n::s().server_label, &self.login_addr);
            if hosting && !hide_address {
                info_row(
                    ui,
                    i18n::s().my_address,
                    &format!("{}:{}", my_ip, DEFAULT_PORT),
                );
                if my_tailscale {
                    ui.label(
                        RichText::new(i18n::s().tailscale_hint)
                            .size(11.0)
                            .color(pal().accent),
                    );
                }
            }
            ui.add_space(12.0);
            if self.profile_edit {
                field(
                    ui,
                    i18n::s().label_your_name,
                    &mut self.profile_name,
                    &me.name,
                    false,
                );
                field(
                    ui,
                    i18n::s().label_password,
                    &mut self.profile_password,
                    i18n::s().password_optional,
                    true,
                );
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    if settings_button(ui, i18n::s().save_file) {
                        save_profile = true;
                    }
                    ui.add_space(8.0);
                    if soft_button(ui, i18n::s().cancel, 36.0).clicked() {
                        cancel_edit = true;
                    }
                });
            } else {
                if soft_button(ui, i18n::s().edit_profile, 36.0).clicked() {
                    start_edit = true;
                }
                ui.add_space(6.0);
                if soft_button(ui, i18n::s().logout, 36.0).clicked() {
                    logout = true;
                }
            }
        }
        });

        if back {
            self.show_profile = false;
            self.profile_edit = false;
        }
        if start_edit {
            if let Some(me) = &self.me {
                self.profile_name = me.name.clone();
            }
            self.profile_password.clear();
            self.profile_edit = true;
        }
        if cancel_edit {
            self.profile_edit = false;
            self.profile_password.clear();
        }
        if save_profile && self.status == ConnStatus::Online {
            let name = self.profile_name.trim().to_string();
            let password = if self.profile_password.is_empty() {
                None
            } else {
                Some(self.profile_password.clone())
            };
            self.net.send(ClientMsg::UpdateProfile {
                name,
                new_password: password,
            });
            self.profile_password.clear();
        }
        if logout {
            self.logout();
        }
    }

    fn settings_window(&mut self, ctx: &Context) {
        if !self.show_settings {
            return;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) && !self.show_emoji {
            self.show_settings = false;
            self.settings_open_time = 0.0;
            return;
        }
        let c = pal();
        let mut open = true;
        let mut chosen: Option<&'static str> = None;
        let mut lang_choice: Option<crate::i18n::Lang> = None;
        let mut scale = self.scale;
        let mut animations = self.animations;
        let mut show_backdrop = self.show_backdrop;
        let mut hide_address = self.hide_address;
        let mut hide_presence = self.hide_presence;
        let mut clear_cache = false;
        let cache_count = ctx
            .data(|d| d.get_temp::<Vec<u64>>(Id::new("iskra_att_order")))
            .map(|v| v.len())
            .unwrap_or(0);
        let mut close = false;

        // Появление: лёгкий подъём и растворение, как у окон macOS.
        let now = ctx.input(|i| i.time);
        if self.settings_open_time <= 0.0 {
            self.settings_open_time = now;
        }
        let appear = if animations_on() {
            ease_out(((now - self.settings_open_time) / 0.18) as f32)
        } else {
            1.0
        };
        if appear < 1.0 {
            ctx.request_repaint();
        }

        egui::Window::new(i18n::s().settings)
            .id(Id::new("settings"))
            .open(&mut open)
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .anchor(
                Align2::CENTER_CENTER,
                Vec2::new(0.0, (1.0 - appear) * 14.0),
            )
            .frame(
                Frame::none()
                    .fill(c.panel)
                    .rounding(22.0)
                    .stroke(Stroke::new(1.0_f32, c.line))
                    .shadow(window_shadow())
                    .inner_margin(Margin::same(22.0)),
            )
            .show(ctx, |ui| {
                ui.set_opacity(appear);
                ui.set_width(508.0);
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.label(
                            RichText::new(i18n::s().settings)
                                .font(FontId::new(20.0, bold()))
                                .color(c.text),
                        );
                        ui.label(
                            RichText::new(i18n::s().settings_sub)
                                .size(12.0)
                                .color(c.text_muted),
                        );
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::new(30.0, 30.0), Sense::click());
                        let hovered = resp.hovered();
                        if hovered {
                            ui.painter().circle_filled(rect.center(), 15.0, c.hover);
                        }
                        close_icon(
                            ui.painter(),
                            rect.center(),
                            5.0,
                            if hovered { c.text } else { c.text_muted },
                        );
                        if resp
                            .on_hover_cursor(CursorIcon::PointingHand)
                            .clicked()
                        {
                            close = true;
                        }
                    });
                });
                ui.add_space(12.0);
                // Средняя часть прокручивается, если окно низкое.
                let list_h = (ctx.screen_rect().height() - 215.0).clamp(280.0, 420.0);
                ScrollArea::vertical()
                    .auto_shrink([false, true])
                    .max_height(list_h)
                    .show(ui, |ui| {
                        section_label(ui, i18n::s().theme_section, c.text_muted);
                        ui.add_space(9.0);

                        ui.spacing_mut().item_spacing.x = 10.0;
                        for row in THEMES.chunks(2) {
                            ui.horizontal(|ui| {
                                for theme in row {
                                    if theme_card(ui, theme, &self.theme_id) {
                                        chosen = Some(theme.id);
                                    }
                                }
                            });
                            ui.add_space(10.0);
                        }

                        ui.add_space(4.0);
                        ui.horizontal(|ui| {
                            section_label(ui, i18n::s().language_section, c.text_muted);
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                for lang in crate::i18n::LANGS.iter().rev() {
                                    if lang_chip(ui, lang.native(), *lang == crate::i18n::lang()) {
                                        lang_choice = Some(*lang);
                                    }
                                }
                            });
                        });

                        ui.add_space(14.0);
                        section_label(ui, i18n::s().interface_section, c.text_muted);
                        ui.add_space(9.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(i18n::s().scale_label)
                                    .size(13.0)
                                    .color(c.text_dim),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                for (label, value) in [
                                    ("125 %", 1.25_f32),
                                    ("110 %", 1.10),
                                    ("100 %", 1.00),
                                    ("90 %", 0.90),
                                ] {
                                    if scale_chip(ui, label, value, scale) {
                                        scale = value;
                                    }
                                }
                            });
                        });
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(i18n::s().animations_label)
                                        .size(13.5)
                                        .color(c.text),
                                );
                                ui.label(
                                    RichText::new(i18n::s().animations_hint)
                                        .size(11.5)
                                        .color(c.text_muted),
                                );
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if toggle_switch(ui, animations) {
                                    animations = !animations;
                                }
                            });
                        });

                        ui.add_space(16.0);
                        section_label(ui, i18n::s().theme_settings, c.text_muted);
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(i18n::s().backdrop_label)
                                    .size(13.5)
                                    .color(c.text),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if toggle_switch(ui, show_backdrop) {
                                    show_backdrop = !show_backdrop;
                                }
                            });
                        });

                        ui.add_space(16.0);
                        section_label(ui, i18n::s().privacy_section, c.text_muted);
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(i18n::s().hide_address)
                                    .size(13.5)
                                    .color(c.text),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if toggle_switch(ui, hide_address) {
                                    hide_address = !hide_address;
                                }
                            });
                        });
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(i18n::s().hide_presence)
                                    .size(13.5)
                                    .color(c.text),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if toggle_switch(ui, hide_presence) {
                                    hide_presence = !hide_presence;
                                }
                            });
                        });

                        ui.add_space(16.0);
                        section_label(ui, i18n::s().memory_section, c.text_muted);
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new(format!(
                                    "{}: {}",
                                    i18n::s().cache_label,
                                    cache_count
                                ))
                                .size(13.5)
                                .color(c.text),
                            );
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if settings_button(ui, i18n::s().cache_clear) {
                                    clear_cache = true;
                                }
                            });
                        });

                        ui.add_space(16.0);
                        section_label(ui, i18n::s().about_section, c.text_muted);
                        ui.add_space(8.0);
                        info_row(ui, i18n::s().author_label, i18n::s().author_value);
                        info_row(ui, i18n::s().version_label, env!("CARGO_PKG_VERSION"));
                        info_row(ui, i18n::s().license_label, "MIT");
                    });

                ui.add_space(12.0);
                let line_y = ui.cursor().top();
                ui.painter().line_segment(
                    [
                        egui::pos2(ui.max_rect().left(), line_y),
                        egui::pos2(ui.max_rect().right(), line_y),
                    ],
                    Stroke::new(1.0_f32, c.line),
                );
                ui.add_space(14.0);
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{} {}  ·  {}",
                            i18n::s().app_name,
                            env!("CARGO_PKG_VERSION"),
                            i18n::theme_name(&self.theme_id)
                        ))
                        .size(11.0)
                        .color(c.text_muted),
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if settings_button(ui, i18n::s().done) {
                            close = true;
                        }
                    });
                });
            });

        if let Some(id) = chosen {
            self.theme_id = id.to_string();
            crate::theme::apply(ctx, id, true);
            self.cfg.theme = Some(self.theme_id.clone());
            save_config(&self.cfg);
        }
        if let Some(lang) = lang_choice {
            crate::i18n::set(lang);
            self.cfg.language = Some(lang.id().to_string());
            save_config(&self.cfg);
        }
        if (scale - self.scale).abs() > 0.001 {
            self.scale = scale;
            ctx.set_zoom_factor(scale);
            self.cfg.scale = Some(scale);
            save_config(&self.cfg);
        }
        if animations != self.animations {
            self.animations = animations;
            crate::theme::set_animation(ctx, animations);
            self.cfg.animations = Some(animations);
            save_config(&self.cfg);
        }
        if show_backdrop != self.show_backdrop {
            self.show_backdrop = show_backdrop;
            self.cfg.show_backdrop = Some(show_backdrop);
            save_config(&self.cfg);
        }
        if hide_address != self.hide_address {
            self.hide_address = hide_address;
            self.cfg.hide_address = Some(hide_address);
            save_config(&self.cfg);
        }
        if hide_presence != self.hide_presence {
            self.hide_presence = hide_presence;
            self.cfg.hide_presence = Some(hide_presence);
            save_config(&self.cfg);
        }
        if clear_cache {
            clear_attachment_cache(ctx);
        }
        if close || !open {
            self.show_settings = false;
            self.settings_open_time = 0.0;
        }
    }

    fn show_toast(&mut self, ctx: &Context) {
        if self.me.is_none() {
            return;
        }
        if let Some((text, at)) = self.notice.clone() {
            let appear = if animations_on() {
                ease_out(((self.time - at) / 0.18) as f32)
            } else {
                1.0
            };
            if appear < 1.0 {
                ctx.request_repaint();
            }
            egui::Area::new(Id::new("toast"))
                .order(egui::Order::Tooltip)
                .anchor(
                    Align2::CENTER_TOP,
                    Vec2::new(0.0, 18.0 - (1.0 - appear) * 10.0),
                )
                .show(ctx, |ui| {
                    ui.set_opacity(appear);
                    Frame::none()
                        .fill(pal().panel)
                        .rounding(12.0)
                        .stroke(Stroke::new(1.0_f32, pal().line))
                        .inner_margin(Margin::symmetric(14.0, 8.0))
                        .show(ui, |ui| {
                            ui.label(RichText::new(text).size(12.5).color(pal().text_dim));
                        });
                });
        }
    }
    /// Первый кадр: аккуратно ставим окно по центру экрана, а если оно почти
    /// во всю высоту — прижимаем к верху, чтобы не заезжать под панель задач.
    fn place_window(&mut self, ctx: &Context) {
        if self.positioned {
            return;
        }
        let info = ctx.input(|i| i.viewport().clone());
        let (Some(monitor), Some(outer)) = (info.monitor_size, info.outer_rect) else {
            return;
        };
        // egui отдаёт размер монитора в физических пикселях, а окно — в points.
        let ppp = info.native_pixels_per_point.unwrap_or(1.0).max(0.1);
        let monitor = monitor / ppp;
        let spare = monitor.y - outer.height();
        let x = ((monitor.x - outer.width()) * 0.5).max(0.0);
        let y = if spare > 80.0 {
            (spare * 0.5 - 20.0).max(0.0)
        } else {
            0.0
        };
        ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(egui::pos2(x, y)));
        self.positioned = true;
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _frame: &mut eframe::Frame) {
        self.place_window(ctx);
        self.time = ctx.input(|i| i.time);
        self.handle_net(ctx);
        self.request_attachments(ctx);
        if let Some((_, at)) = &self.notice {
            if self.time - *at > 6.0 {
                self.notice = None;
            }
        }
        self.set_title(ctx);
        if ctx.input(|i| i.key_pressed(Key::Escape)) && self.show_profile {
            self.show_profile = false;
            self.profile_edit = false;
        }
        crate::theme::tick(ctx);
        if self.me.is_some() {
            self.main_ui(ctx);
        } else {
            self.login_ui(ctx);
        }
        self.settings_window(ctx);
        if self.show_emoji || self.connecting || self.any_typing() {
            ctx.request_repaint_after(Duration::from_millis(150));
        }
    }
}

// ---------------------------------------------------------------- элементы

fn field(
    ui: &mut Ui,
    label: &str,
    value: &mut String,
    hint: &str,
    password: bool,
) -> egui::Response {
    ui.label(RichText::new(label).size(11.5).color(pal().text_muted));
    ui.add_space(3.0);
    let mut response = None;
    Frame::none()
        .fill(pal().field)
        .rounding(12.0)
        .stroke(Stroke::new(1.0_f32, pal().line))
        .inner_margin(Margin::symmetric(13.0, 9.0))
        .show(ui, |ui| {
            let mut edit = TextEdit::singleline(value)
                .frame(false)
                .hint_text(RichText::new(hint).size(14.5).color(pal().text_muted))
                .desired_width(f32::INFINITY)
                .text_color(pal().text)
                .font(FontId::new(14.5, FontFamily::Proportional))
                .margin(Margin::ZERO);
            if password {
                edit = edit.password(true);
            }
            response = Some(ui.add(edit));
        });
    ui.add_space(11.0);
    response.unwrap_or_else(|| ui.allocate_response(Vec2::ZERO, Sense::hover()))
}

fn info_row(ui: &mut Ui, label: &str, value: &str) {
    ui.horizontal(|ui| {
        ui.label(RichText::new(label).size(12.0).color(pal().text_muted));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(value).size(12.0).color(pal().text_dim));
        });
    });
    ui.add_space(4.0);
}

fn header_button(ui: &mut Ui, id: &str, center: Pos2) -> bool {
    let rect = Rect::from_center_size(center, Vec2::new(38.0, 38.0));
    ui.interact(rect, Id::new(id), Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
        .clicked()
}

fn chat_row(
    ui: &mut Ui,
    chat: &ChatSummary,
    selected: bool,
    my_id: u64,
    typing: bool,
    appear: f32,
) -> bool {
    let (full, resp) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), 72.0),
        Sense::click(),
    );
    let resp = resp.on_hover_cursor(CursorIcon::PointingHand);
    let clicked = resp.clicked();
    let appear = appear.clamp(0.0, 1.0);
    let full = full.translate(Vec2::new((1.0 - appear) * 14.0, 0.0));
    ui.set_opacity(appear);
    let rect = Rect::from_min_max(
        egui::pos2(full.left() + 8.0, full.top()),
        egui::pos2(full.right() - 8.0, full.bottom()),
    );

    // Выбранный чат — янтарная плашка с тёмным текстом, как в макете.
    let hover = anim_bool(
        ui.ctx(),
        ui.id().with(("row", chat.user.id)),
        resp.hovered(),
        0.14,
    );
    let painter = ui.painter();
    if selected {
        let fill = if crate::theme::id() == "glass" {
            with_alpha(pal().accent, 0.70)
        } else {
            pal().accent
        };
        painter.rect_filled(rect, 16.0, fill);
    } else if hover > 0.0 {
        painter.rect_filled(rect, 16.0, with_alpha(pal().hover, hover));
    }

    let avatar_center = egui::pos2(rect.left() + 36.0, rect.center().y);
    avatar(
        painter,
        avatar_center,
        26.0,
        &chat.user.name,
        chat.user.color,
        None,
    );

    let on_row = if selected { pal().on_accent } else { pal().text };
    let text_left = rect.left() + 74.0;
    let time_font = FontId::new(11.5, FontFamily::Proportional);
    let time_text = timefmt::list_time(chat.last_ts);
    let time_width = ui
        .painter()
        .layout_no_wrap(time_text.clone(), time_font.clone(), pal().text_muted)
        .size()
        .x;
    let name = elide(
        ui,
        &chat.user.name,
        FontId::new(15.5, bold()),
        rect.right() - text_left - time_width - 26.0,
    );
    painter.text(
        egui::pos2(text_left, rect.top() + 25.0),
        Align2::LEFT_CENTER,
        name,
        FontId::new(15.5, bold()),
        on_row,
    );

    let preview_text = if typing {
        i18n::s().typing.to_string()
    } else if chat.last_ts == 0 {
        format!("@{}", chat.user.username)
    } else {
        let body = preview_clean(&chat.last_text);
        if chat.last_from == my_id {
            format!("{}{}", i18n::s().you_prefix, body)
        } else {
            body
        }
    };
    let preview_color = if selected {
        with_alpha(pal().on_accent, 0.68)
    } else if typing {
        pal().accent
    } else {
        pal().text_dim
    };
    let preview_limit = if chat.unread > 0 {
        rect.right() - text_left - 48.0
    } else {
        rect.right() - text_left - 16.0
    };
    let preview = elide(
        ui,
        &preview_text,
        FontId::new(13.5, FontFamily::Proportional),
        preview_limit.max(24.0),
    );
    painter.text(
        egui::pos2(text_left, rect.top() + 48.0),
        Align2::LEFT_CENTER,
        preview,
        FontId::new(13.5, FontFamily::Proportional),
        preview_color,
    );

    let time_color = if selected {
        with_alpha(pal().on_accent, 0.72)
    } else if chat.unread > 0 {
        pal().accent
    } else {
        pal().text_muted
    };
    painter.text(
        egui::pos2(rect.right() - 14.0, rect.top() + 25.0),
        Align2::RIGHT_CENTER,
        time_text,
        time_font,
        time_color,
    );

    if chat.unread > 0 {
        let badge = egui::pos2(rect.right() - 24.0, rect.top() + 48.0);
        let (badge_fill, badge_text) = if selected {
            (pal().on_accent, pal().accent)
        } else {
            (pal().accent, pal().on_accent)
        };
        painter.circle_filled(badge, 10.0, badge_fill);
        painter.text(
            badge,
            Align2::CENTER_CENTER,
            if chat.unread > 99 {
                "99+".to_string()
            } else {
                chat.unread.to_string()
            },
            FontId::new(10.5, bold()),
            badge_text,
        );
    }

    ui.set_opacity(1.0);
    clicked
}

fn paint_messages(ui: &mut Ui, msgs: &[Message], my_id: u64, read_up: i64) {
    let mut last_day = String::new();
    for msg in msgs {
        let day = timefmt::date_label(msg.ts);
        if day != last_day {
            last_day = day.clone();
            ui.add_space(9.0);
            chip(ui, &day);
            ui.add_space(9.0);
        }
        bubble(ui, msg, msg.from == my_id, read_up);
    }
}

/// Заголовок раздела в настройках.
fn section_label(ui: &mut Ui, text: &str, color: Color32) {
    ui.label(
        RichText::new(text)
            .font(FontId::new(11.0, bold()))
            .color(color),
    );
}

/// Карточка темы: мини-превью чата в её цветах и название.
fn theme_card(ui: &mut Ui, theme: &ThemeDef, current: &str) -> bool {
    let p = theme.pal;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(246.0, 92.0), Sense::click());
    let selected = theme.id == current;
    let painter = ui.painter();
    painter.rect_filled(rect, 14.0, p.panel);

    // Миниатюра: панель, список чатов и два пузыря сообщений.
    let prev = Rect::from_min_size(rect.min + Vec2::new(12.0, 12.0), Vec2::new(72.0, 68.0));
    painter.rect_filled(prev, 10.0, p.bg);
    painter.rect_filled(
        Rect::from_min_size(prev.min, Vec2::new(20.0, 68.0)),
        egui::Rounding {
            nw: 8.0,
            sw: 8.0,
            ne: 0.0,
            se: 0.0,
        },
        p.sidebar,
    );
    painter.rect_filled(
        Rect::from_min_size(prev.min + Vec2::new(26.0, 14.0), Vec2::new(36.0, 11.0)),
        5.5,
        p.in_bubble,
    );
    painter.rect_filled(
        Rect::from_min_size(prev.min + Vec2::new(33.0, 32.0), Vec2::new(32.0, 11.0)),
        5.5,
        p.out_bubble,
    );
    painter.rect_filled(
        Rect::from_min_size(prev.min + Vec2::new(26.0, 50.0), Vec2::new(26.0, 9.0)),
        4.5,
        p.field,
    );
    painter.circle_filled(prev.min + Vec2::new(59.0, 46.0), 5.5, p.accent);

    painter.text(
        rect.min + Vec2::new(96.0, 31.0),
        Align2::LEFT_CENTER,
        i18n::theme_name(theme.id),
        FontId::new(14.5, bold()),
        p.text,
    );
    painter.text(
        rect.min + Vec2::new(96.0, 51.0),
        Align2::LEFT_CENTER,
        i18n::theme_hint(theme.id),
        FontId::new(11.5, FontFamily::Proportional),
        p.text_dim,
    );

    let border = if selected {
        Stroke::new(2.0_f32, pal().accent)
    } else if resp.hovered() {
        Stroke::new(1.5_f32, pal().text_muted)
    } else {
        Stroke::new(1.0_f32, p.line)
    };
    painter.rect_stroke(rect, 14.0, border);

    if selected {
        let badge = rect.right_top() + Vec2::new(-18.0, 18.0);
        painter.circle_filled(badge, 9.0, pal().accent);
        painter.text(
            badge,
            Align2::CENTER_CENTER,
            "✓",
            FontId::new(10.0, bold()),
            pal().on_accent,
        );
    }

    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// Кнопка выбора масштаба интерфейса.
fn scale_chip(ui: &mut Ui, label: &str, value: f32, current: f32) -> bool {
    let c = pal();
    let selected = (current - value).abs() < 0.001;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(58.0, 28.0), Sense::click());
    let hover = anim_bool(
        ui.ctx(),
        ui.id().with(("scale", label)),
        resp.hovered(),
        0.14,
    );
    let fill = if selected {
        mix(c.accent, c.accent_hover, hover * 0.7)
    } else {
        mix(c.field, c.hover, hover)
    };
    ui.painter().rect_filled(rect, 9.0, fill);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::new(11.5, bold()),
        if selected { c.on_accent } else { c.text_dim },
    );
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// Чип выбора языка: название всегда на самом языке.
fn lang_chip(ui: &mut Ui, label: &str, selected: bool) -> bool {
    let c = pal();
    let color = if selected { c.on_accent } else { c.text_dim };
    let font = FontId::new(12.0, bold());
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font.clone(), color);
    let width = (galley.size().x + 26.0).max(64.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::click());
    let hover = anim_bool(
        ui.ctx(),
        ui.id().with(("lang", label)),
        resp.hovered(),
        0.14,
    );
    let fill = if selected {
        mix(c.accent, c.accent_hover, hover * 0.7)
    } else {
        mix(c.field, c.hover, hover)
    };
    ui.painter().rect_filled(rect, 10.0, fill);
    ui.painter().galley(
        rect.center() - galley.size() * 0.5,
        galley,
        color,
    );
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// Переключатель «вкл/выкл» с плавно переезжающим кружком.
fn toggle_switch(ui: &mut Ui, on: bool) -> bool {
    let c = pal();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(42.0, 24.0), Sense::click());
    let t = anim_bool(ui.ctx(), ui.id().with("toggle_switch"), on, 0.16);
    let painter = ui.painter();
    painter.rect_filled(rect, 12.0, mix(c.field, c.accent, t));
    let knob_x = rect.left() + 13.0 + (rect.width() - 26.0) * t;
    painter.circle_filled(
        egui::pos2(knob_x, rect.center().y),
        9.0,
        mix(c.text_muted, c.on_accent, t),
    );
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

/// Небольшая акцентная кнопка для нижней строки настроек.
fn settings_button(ui: &mut Ui, label: &str) -> bool {
    let c = pal();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(96.0, 36.0), Sense::click());
    let hover = anim_bool(
        ui.ctx(),
        ui.id().with(("settings_btn", label)),
        resp.hovered(),
        0.14,
    );
    let down = anim_bool(
        ui.ctx(),
        ui.id().with(("settings_btn_down", label)),
        resp.is_pointer_button_down_on(),
        0.07,
    );
    let fill = mix(mix(c.accent, c.accent_hover, hover), c.text, down * 0.10);
    let k = 1.0 + 0.012 * hover - 0.018 * down;
    let draw = Rect::from_center_size(rect.center(), rect.size() * k);
    ui.painter().rect_filled(draw, 11.0, fill);
    ui.painter().text(
        draw.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::new(13.0 * k, bold()),
        c.on_accent,
    );
    resp.on_hover_cursor(CursorIcon::PointingHand).clicked()
}

fn bubble(ui: &mut Ui, msg: &Message, mine: bool, read_up: i64) {
    let avail = ui.available_width();
    let max_text_width = (avail * 0.66).clamp(120.0, 580.0);

    let text_color = if mine { pal().on_accent } else { pal().text };
    let font = FontId::new(15.0, FontFamily::Proportional);
    // Эмодзи в обычном тексте egui рисует чёрно-белыми, поэтому известные
    // эмодзи подставляем цветными картинками. Одиночные — крупнее.
    let big_emoji = emoji_only(&msg.text);
    let emoji_size = if big_emoji { 30.0 } else { 19.0 };
    let (lines, text_size) = rich_lines(
        ui,
        &msg.text,
        &font,
        text_color,
        max_text_width,
        emoji_size,
    );

    let read = read_up >= msg.ts;
    let raw_time = timefmt::hhmm(msg.ts);
    let meta_text = match (mine, read) {
        (true, true) => format!("✓✓  {}", raw_time),
        (true, false) => format!("✓  {}", raw_time),
        (false, _) => raw_time.clone(),
    };
    let meta_color = if mine {
        if read {
            pal().out_meta
        } else {
            pal().out_meta_dim
        }
    } else {
        pal().text_muted
    };
    let meta_galley = ui.fonts(|f| {
        f.layout_no_wrap(
            meta_text,
            FontId::new(11.0, FontFamily::Proportional),
            meta_color,
        )
    });
    let meta_size = meta_galley.size();

    let pad_x = 14.0;
    let pad_y = 9.0;
    let gap = 4.0;
    let text_h = if msg.text.is_empty() { 0.0 } else { text_size.y };

    // Вложение: картинка показывается превью, остальные файлы — карточкой.
    let attachment = msg.attachment.as_ref();
    let has_att = attachment.is_some();
    let ctx = ui.ctx().clone();
    let att_tex = attachment
        .and_then(|a| ctx.data(|d| d.get_temp::<Option<egui::TextureHandle>>(tex_key(a.id))))
        .flatten();
    let att_progress = attachment
        .and_then(|a| ctx.data(|d| d.get_temp::<(usize, usize)>(progress_key(a.id))))
        .unwrap_or((0, 0));
    let att_bytes = attachment.and_then(|a| ctx.data(|d| d.get_temp::<Vec<u8>>(bytes_key(a.id))));
    let att_ready = att_progress.0 >= att_progress.1 && att_progress.1 > 0;
    let (att_w, att_h) = if let Some(tex) = &att_tex {
        let [tw, th] = tex.size();
        let scale = (260.0 / tw as f32).min(180.0 / th as f32).min(1.0);
        (tw as f32 * scale, th as f32 * scale)
    } else if has_att {
        (250.0, 52.0)
    } else {
        (0.0, 0.0)
    };

    // Время стараемся поставить в строку с текстом, как в макете.
    let last_w = lines.last().map(|l| l.width).unwrap_or(0.0);
    let inline_gap = 6.0;
    let inline = !has_att && last_w + inline_gap + meta_size.x <= max_text_width;
    let content_w = text_size.x.max(att_w);
    let content_h = text_h + if has_att { gap + att_h } else { 0.0 };
    let bubble_w = if inline {
        content_w.max(last_w + inline_gap + meta_size.x)
    } else {
        content_w.max(meta_size.x)
    } + pad_x * 2.0;
    let bubble_h = if inline {
        content_h.max(meta_size.y) + pad_y * 2.0
    } else {
        content_h + gap + meta_size.y + pad_y * 2.0
    };

    let layout = if mine {
        Layout::right_to_left(Align::TOP)
    } else {
        Layout::left_to_right(Align::TOP)
    };

    ui.with_layout(layout, |ui| {
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(bubble_w, bubble_h), Sense::click());
        let fill = if mine { pal().out_bubble } else { pal().in_bubble };
        let rounding = if mine {
            egui::Rounding {
                nw: 18.0,
                ne: 18.0,
                sw: 18.0,
                se: 4.0,
            }
        } else {
            egui::Rounding {
                nw: 18.0,
                ne: 18.0,
                sw: 4.0,
                se: 18.0,
            }
        };
        let painter = ui.painter();
        painter.rect_filled(rect, rounding, fill);

        let tex = ui
            .ctx()
            .data(|d| d.get_temp::<egui::TextureHandle>(Id::new("iskra_emoji_sheet_tex")));
        let mut y = rect.top() + pad_y;
        if !msg.text.is_empty() {
            for line in &lines {
                for item in &line.items {
                    match item {
                        RichItem::Text(g, x) => {
                            let dy = (line.height - g.size().y) * 0.5;
                            painter.galley(
                                egui::pos2(rect.left() + pad_x + x, y + dy),
                                g.clone(),
                                text_color,
                            );
                        }
                        RichItem::Emoji(idx, x) => {
                            if let Some(tex) = &tex {
                                let dy = (line.height - emoji_size) * 0.5;
                                let image = Rect::from_min_size(
                                    egui::pos2(rect.left() + pad_x + x, y + dy),
                                    Vec2::splat(emoji_size),
                                );
                                painter.image(tex.id(), image, emoji_uv(*idx), Color32::WHITE);
                            }
                        }
                    }
                }
                y += line.height;
            }
        }

        if let Some(att) = attachment {
            let ay = rect.top() + pad_y + text_h + if text_h > 0.0 { gap } else { 0.0 };
            if let Some(tex) = &att_tex {
                let image = Rect::from_min_size(
                    egui::pos2(rect.left() + pad_x, ay),
                    Vec2::new(att_w, att_h),
                );
                painter.image(
                    tex.id(),
                    image,
                    Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    Color32::WHITE,
                );
                if att_bytes.is_some() {
                    let btn = Rect::from_center_size(
                        egui::pos2(image.right() - 20.0, image.bottom() - 20.0),
                        Vec2::splat(28.0),
                    );
                    painter.rect_filled(btn, 14.0, Color32::from_black_alpha(150));
                    painter.text(
                        btn.center(),
                        Align2::CENTER_CENTER,
                        "↓",
                        FontId::new(17.0, bold()),
                        Color32::WHITE,
                    );
                    if ui
                        .interact(btn, Id::new(("save_img", msg.id)), Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked()
                    {
                        if let Some(b) = &att_bytes {
                            save_generated_file(&att.name, b);
                        }
                    }
                }
            } else {
                let card = Rect::from_min_size(
                    egui::pos2(rect.left() + pad_x, ay),
                    Vec2::new(att_w, att_h),
                );
                painter.rect_filled(
                    card,
                    12.0,
                    mix(fill, Color32::WHITE, if pal().dark { 0.07 } else { 0.0 }),
                );
                let bytes = &att_bytes;
                let name = elide(
                    ui,
                    &att.name,
                    FontId::new(12.5, FontFamily::Proportional),
                    att_w - 112.0,
                );
                clip_icon(
                    painter,
                    egui::pos2(card.left() + 18.0, card.center().y - 7.0),
                    8.0,
                    text_color,
                );
                painter.text(
                    egui::pos2(card.left() + 34.0, card.top() + 14.0),
                    Align2::LEFT_CENTER,
                    name,
                    FontId::new(12.5, bold()),
                    text_color,
                );
                let detail = if att_ready {
                    format!("{} · {}", i18n::s().file_label, format_size(att.size))
                } else {
                    format!(
                        "{} · {} %",
                        i18n::s().file_label,
                        if att_progress.1 > 0 {
                            att_progress.0 * 100 / att_progress.1
                        } else {
                            0
                        }
                    )
                };
                painter.text(
                    egui::pos2(card.left() + 34.0, card.top() + 34.0),
                    Align2::LEFT_CENTER,
                    detail,
                    FontId::new(10.5, FontFamily::Proportional),
                    if mine { mix(text_color, Color32::WHITE, 0.25) } else { pal().text_dim },
                );
                // Полоса прогресса, пока файл скачивается.
                if !att_ready && att_progress.1 > 0 {
                    let bar = Rect::from_min_max(
                        egui::pos2(card.left() + 10.0, card.bottom() - 6.0),
                        egui::pos2(card.right() - 10.0, card.bottom() - 3.0),
                    );
                    painter.rect_filled(bar, 2.0, mix(fill, text_color, 0.12));
                    let frac = att_progress.0 as f32 / att_progress.1 as f32;
                    let done = Rect::from_min_max(
                        bar.min,
                        egui::pos2(bar.min.x + bar.width() * frac, bar.max.y),
                    );
                    painter.rect_filled(done, 2.0, pal().accent);
                }
                if bytes.is_some() {
                    let save_rect = Rect::from_min_max(
                        egui::pos2(card.right() - 62.0, card.top() + 8.0),
                        egui::pos2(card.right() - 8.0, card.bottom() - 8.0),
                    );
                    let clicked = ui
                        .interact(save_rect, Id::new(("save_att", msg.id)), Sense::click())
                        .on_hover_cursor(CursorIcon::PointingHand)
                        .clicked();
                    if clicked {
                        if let Some(b) = &bytes {
                            save_generated_file(&att.name, b);
                        }
                    }
                    painter.text(
                        save_rect.center(),
                        Align2::CENTER_CENTER,
                        i18n::s().save_file,
                        FontId::new(11.0, bold()),
                        if mine { pal().on_accent } else { pal().accent },
                    );
                }
            }
        }

        let meta_x = if inline {
            rect.left() + pad_x + last_w + inline_gap
        } else {
            rect.right() - pad_x - meta_size.x
        };
        painter.galley(
            egui::pos2(meta_x, rect.bottom() - pad_y - meta_size.y),
            meta_galley,
            meta_color,
        );

        resp.on_hover_cursor(CursorIcon::PointingHand)
            .context_menu(|ui| {
                if ui.button(i18n::s().copy_text).clicked() {
                    ui.output_mut(|out| out.copied_text = msg.text.clone());
                    ui.close_menu();
                }
            });
    });
    ui.add_space(5.0);
}

