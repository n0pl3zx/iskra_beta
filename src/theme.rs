//! Оформление «Искры»: темы, шрифты, иконки и мелкие помощники отрисовки.

use egui::{
    Align2, Color32, Context, FontData, FontDefinitions, FontFamily, FontId, Painter, Pos2, Rect,
    Response, Sense, Shape, Stroke, Ui, Vec2,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::RwLock;
use std::time::Instant;

// ------------------------------------------------------------------ темы

/// Набор цветов одного оформления. Значения копируются, поэтому палитру
/// можно безопасно брать из любого места интерфейса.
#[derive(Clone, Copy, PartialEq)]
pub struct Palette {
    pub dark: bool,
    pub bg: Color32,
    pub sidebar: Color32,
    pub panel: Color32,
    pub field: Color32,
    pub hover: Color32,
    pub selected: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_muted: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub on_accent: Color32,
    pub out_bubble: Color32,
    pub in_bubble: Color32,
    pub out_meta: Color32,
    pub out_meta_dim: Color32,
    pub online: Color32,
    pub line: Color32,
    pub danger: Color32,
    pub warn: Color32,
    pub avatars: [Color32; 8],
}

impl Palette {
    /// Смешивает две палитры: используется для плавной смены темы.
    fn blend(a: &Palette, b: &Palette, t: f32) -> Palette {
        Palette {
            dark: b.dark,
            bg: mix(a.bg, b.bg, t),
            sidebar: mix(a.sidebar, b.sidebar, t),
            panel: mix(a.panel, b.panel, t),
            field: mix(a.field, b.field, t),
            hover: mix(a.hover, b.hover, t),
            selected: mix(a.selected, b.selected, t),
            text: mix(a.text, b.text, t),
            text_dim: mix(a.text_dim, b.text_dim, t),
            text_muted: mix(a.text_muted, b.text_muted, t),
            accent: mix(a.accent, b.accent, t),
            accent_hover: mix(a.accent_hover, b.accent_hover, t),
            on_accent: mix(a.on_accent, b.on_accent, t),
            out_bubble: mix(a.out_bubble, b.out_bubble, t),
            in_bubble: mix(a.in_bubble, b.in_bubble, t),
            out_meta: mix(a.out_meta, b.out_meta, t),
            out_meta_dim: mix(a.out_meta_dim, b.out_meta_dim, t),
            online: mix(a.online, b.online, t),
            line: mix(a.line, b.line, t),
            danger: mix(a.danger, b.danger, t),
            warn: mix(a.warn, b.warn, t),
            avatars: std::array::from_fn(|i| mix(a.avatars[i], b.avatars[i], t)),
        }
    }
}

pub struct ThemeDef {
    pub id: &'static str,
    pub pal: Palette,
}

/// Полупрозрачный цвет для константных палитр: RGB задаётся без умножения.
const fn faint(r: u8, g: u8, b: u8, a: u8) -> Color32 {
    Color32::from_rgba_premultiplied(
        (r as u32 * a as u32 / 255) as u8,
        (g as u32 * a as u32 / 255) as u8,
        (b as u32 * a as u32 / 255) as u8,
        a,
    )
}

/// Мягкие пастельные аватарки из макета: тёмные инициалы на светлом круге.
const PASTELS: [Color32; 8] = [
    Color32::from_rgb(244, 201, 168),
    Color32::from_rgb(185, 212, 240),
    Color32::from_rgb(205, 232, 196),
    Color32::from_rgb(227, 198, 240),
    Color32::from_rgb(247, 220, 165),
    Color32::from_rgb(243, 192, 200),
    Color32::from_rgb(200, 230, 224),
    Color32::from_rgb(216, 212, 240),
];

/// «Искра» — тёмная янтарная тема из макета. Стоит по умолчанию.
const ISKRA: Palette = Palette {
    dark: true,
    bg: Color32::from_rgb(14, 15, 17),
    sidebar: Color32::from_rgb(19, 20, 23),
    panel: Color32::from_rgb(19, 20, 23),
    field: Color32::from_rgb(29, 31, 36),
    hover: Color32::from_rgb(36, 39, 44),
    selected: Color32::from_rgb(42, 46, 52),
    text: Color32::from_rgb(242, 242, 243),
    text_dim: Color32::from_rgb(196, 200, 207),
    text_muted: Color32::from_rgb(139, 144, 152),
    accent: Color32::from_rgb(255, 138, 43),
    accent_hover: Color32::from_rgb(255, 161, 77),
    on_accent: Color32::from_rgb(26, 14, 4),
    out_bubble: Color32::from_rgb(255, 138, 43),
    in_bubble: Color32::from_rgb(32, 34, 38),
    out_meta: faint(26, 14, 4, 175),
    out_meta_dim: faint(26, 14, 4, 125),
    online: Color32::from_rgb(91, 214, 138),
    line: Color32::from_rgb(34, 37, 42),
    danger: Color32::from_rgb(255, 107, 107),
    warn: Color32::from_rgb(255, 194, 77),
    avatars: PASTELS,
};

/// «День» — светлая бумажная тема с тем же янтарным акцентом.
const DAY: Palette = Palette {
    dark: false,
    bg: Color32::from_rgb(250, 249, 245),
    sidebar: Color32::from_rgb(243, 241, 234),
    panel: Color32::from_rgb(255, 255, 255),
    field: Color32::from_rgb(238, 234, 225),
    hover: Color32::from_rgb(231, 226, 216),
    selected: Color32::from_rgb(227, 222, 211),
    text: Color32::from_rgb(28, 27, 25),
    text_dim: Color32::from_rgb(79, 75, 69),
    text_muted: Color32::from_rgb(138, 132, 122),
    accent: Color32::from_rgb(240, 122, 31),
    accent_hover: Color32::from_rgb(217, 106, 18),
    on_accent: Color32::from_rgb(42, 18, 6),
    out_bubble: Color32::from_rgb(240, 122, 31),
    in_bubble: Color32::from_rgb(255, 255, 255),
    out_meta: faint(42, 18, 6, 175),
    out_meta_dim: faint(42, 18, 6, 125),
    online: Color32::from_rgb(31, 165, 92),
    line: Color32::from_rgb(228, 223, 212),
    danger: Color32::from_rgb(194, 65, 58),
    warn: Color32::from_rgb(176, 122, 24),
    avatars: PASTELS,
};

/// «Графит» — нейтральная тёмная тема без цветного акцента.
const GRAPHITE: Palette = Palette {
    dark: true,
    bg: Color32::from_rgb(11, 12, 13),
    sidebar: Color32::from_rgb(17, 19, 21),
    panel: Color32::from_rgb(17, 19, 21),
    field: Color32::from_rgb(27, 30, 33),
    hover: Color32::from_rgb(34, 38, 42),
    selected: Color32::from_rgb(40, 44, 49),
    text: Color32::from_rgb(241, 242, 243),
    text_dim: Color32::from_rgb(185, 189, 195),
    text_muted: Color32::from_rgb(127, 133, 140),
    accent: Color32::from_rgb(230, 232, 234),
    accent_hover: Color32::from_rgb(255, 255, 255),
    on_accent: Color32::from_rgb(18, 20, 23),
    out_bubble: Color32::from_rgb(52, 56, 61),
    in_bubble: Color32::from_rgb(30, 33, 36),
    out_meta: faint(241, 242, 243, 175),
    out_meta_dim: faint(241, 242, 243, 120),
    online: Color32::from_rgb(103, 217, 155),
    line: Color32::from_rgb(35, 38, 42),
    danger: Color32::from_rgb(255, 118, 118),
    warn: Color32::from_rgb(232, 192, 105),
    avatars: PASTELS,
};

/// «Океан» — тёмная прохладная тема с голубым акцентом.
const OCEAN: Palette = Palette {
    dark: true,
    bg: Color32::from_rgb(8, 17, 26),
    sidebar: Color32::from_rgb(12, 22, 32),
    panel: Color32::from_rgb(12, 22, 32),
    field: Color32::from_rgb(19, 32, 44),
    hover: Color32::from_rgb(24, 40, 56),
    selected: Color32::from_rgb(29, 48, 68),
    text: Color32::from_rgb(239, 246, 252),
    text_dim: Color32::from_rgb(174, 196, 214),
    text_muted: Color32::from_rgb(114, 140, 161),
    accent: Color32::from_rgb(79, 184, 255),
    accent_hover: Color32::from_rgb(120, 201, 255),
    on_accent: Color32::from_rgb(4, 18, 28),
    out_bubble: Color32::from_rgb(79, 184, 255),
    in_bubble: Color32::from_rgb(21, 34, 46),
    out_meta: faint(4, 18, 28, 175),
    out_meta_dim: faint(4, 18, 28, 125),
    online: Color32::from_rgb(87, 224, 165),
    line: Color32::from_rgb(23, 39, 53),
    danger: Color32::from_rgb(255, 123, 134),
    warn: Color32::from_rgb(255, 201, 92),
    avatars: PASTELS,
};

/// «Закат» — тёплая тёмная тема с коралловым акцентом.
const SUNSET: Palette = Palette {
    dark: true,
    bg: Color32::from_rgb(24, 15, 17),
    sidebar: Color32::from_rgb(32, 20, 22),
    panel: Color32::from_rgb(32, 20, 22),
    field: Color32::from_rgb(44, 28, 30),
    hover: Color32::from_rgb(54, 34, 36),
    selected: Color32::from_rgb(64, 40, 42),
    text: Color32::from_rgb(252, 238, 235),
    text_dim: Color32::from_rgb(222, 185, 180),
    text_muted: Color32::from_rgb(158, 118, 113),
    accent: Color32::from_rgb(255, 111, 94),
    accent_hover: Color32::from_rgb(255, 143, 124),
    on_accent: Color32::from_rgb(36, 10, 6),
    out_bubble: Color32::from_rgb(255, 111, 94),
    in_bubble: Color32::from_rgb(46, 29, 31),
    out_meta: faint(36, 10, 6, 175),
    out_meta_dim: faint(36, 10, 6, 125),
    online: Color32::from_rgb(104, 214, 142),
    line: Color32::from_rgb(52, 33, 35),
    danger: Color32::from_rgb(255, 120, 120),
    warn: Color32::from_rgb(255, 198, 104),
    avatars: PASTELS,
};

/// «Лес» — тёмная зелёная тема.
const FOREST: Palette = Palette {
    dark: true,
    bg: Color32::from_rgb(10, 19, 15),
    sidebar: Color32::from_rgb(14, 26, 20),
    panel: Color32::from_rgb(14, 26, 20),
    field: Color32::from_rgb(20, 37, 29),
    hover: Color32::from_rgb(26, 46, 36),
    selected: Color32::from_rgb(31, 55, 43),
    text: Color32::from_rgb(235, 248, 239),
    text_dim: Color32::from_rgb(175, 205, 184),
    text_muted: Color32::from_rgb(116, 150, 126),
    accent: Color32::from_rgb(86, 201, 138),
    accent_hover: Color32::from_rgb(120, 222, 165),
    on_accent: Color32::from_rgb(5, 25, 14),
    out_bubble: Color32::from_rgb(86, 201, 138),
    in_bubble: Color32::from_rgb(19, 36, 27),
    out_meta: faint(5, 25, 14, 175),
    out_meta_dim: faint(5, 25, 14, 125),
    online: Color32::from_rgb(110, 230, 160),
    line: Color32::from_rgb(24, 44, 33),
    danger: Color32::from_rgb(255, 122, 122),
    warn: Color32::from_rgb(238, 200, 104),
    avatars: PASTELS,
};

/// «Мята» — светлая прохладная тема с бирюзовым акцентом.
const MINT: Palette = Palette {
    dark: false,
    bg: Color32::from_rgb(242, 250, 247),
    sidebar: Color32::from_rgb(232, 244, 239),
    panel: Color32::from_rgb(255, 255, 255),
    field: Color32::from_rgb(222, 239, 233),
    hover: Color32::from_rgb(214, 233, 226),
    selected: Color32::from_rgb(205, 227, 219),
    text: Color32::from_rgb(20, 38, 34),
    text_dim: Color32::from_rgb(65, 92, 85),
    text_muted: Color32::from_rgb(120, 148, 140),
    accent: Color32::from_rgb(32, 158, 135),
    accent_hover: Color32::from_rgb(23, 134, 114),
    on_accent: Color32::from_rgb(244, 255, 252),
    out_bubble: Color32::from_rgb(32, 158, 135),
    in_bubble: Color32::from_rgb(255, 255, 255),
    out_meta: faint(244, 255, 252, 175),
    out_meta_dim: faint(244, 255, 252, 125),
    online: Color32::from_rgb(34, 166, 110),
    line: Color32::from_rgb(218, 235, 228),
    danger: Color32::from_rgb(190, 66, 66),
    warn: Color32::from_rgb(158, 118, 24),
    avatars: PASTELS,
};

/// «Какао» — тёплая тёмная тема в оттенках кофе.
const COCOA: Palette = Palette {
    dark: true,
    bg: Color32::from_rgb(22, 18, 16),
    sidebar: Color32::from_rgb(30, 25, 22),
    panel: Color32::from_rgb(30, 25, 22),
    field: Color32::from_rgb(42, 35, 31),
    hover: Color32::from_rgb(52, 43, 38),
    selected: Color32::from_rgb(62, 51, 45),
    text: Color32::from_rgb(246, 238, 230),
    text_dim: Color32::from_rgb(208, 190, 174),
    text_muted: Color32::from_rgb(150, 130, 116),
    accent: Color32::from_rgb(214, 158, 102),
    accent_hover: Color32::from_rgb(232, 178, 124),
    on_accent: Color32::from_rgb(38, 22, 10),
    out_bubble: Color32::from_rgb(214, 158, 102),
    in_bubble: Color32::from_rgb(43, 36, 32),
    out_meta: faint(38, 22, 10, 175),
    out_meta_dim: faint(38, 22, 10, 125),
    online: Color32::from_rgb(112, 206, 146),
    line: Color32::from_rgb(48, 40, 35),
    danger: Color32::from_rgb(255, 124, 116),
    warn: Color32::from_rgb(238, 196, 110),
    avatars: PASTELS,
};

/// «Стекло» — тёмная холодная тема с полупрозрачными матовыми поверхностями.
const GLASS: Palette = Palette {
    dark: true,
    bg: Color32::from_rgb(16, 28, 42),
    sidebar: faint(28, 44, 62, 170),
    panel: faint(30, 48, 68, 165),
    field: faint(44, 64, 86, 150),
    hover: faint(54, 76, 100, 165),
    selected: faint(60, 86, 112, 180),
    text: Color32::from_rgb(238, 247, 255),
    text_dim: Color32::from_rgb(190, 210, 228),
    text_muted: Color32::from_rgb(142, 166, 188),
    accent: Color32::from_rgb(110, 196, 232),
    accent_hover: Color32::from_rgb(140, 215, 242),
    on_accent: Color32::from_rgb(8, 28, 40),
    out_bubble: Color32::from_rgb(110, 196, 232),
    in_bubble: faint(40, 60, 82, 160),
    out_meta: faint(8, 28, 40, 175),
    out_meta_dim: faint(8, 28, 40, 125),
    online: Color32::from_rgb(96, 220, 168),
    line: faint(58, 80, 102, 120),
    danger: Color32::from_rgb(255, 124, 132),
    warn: Color32::from_rgb(255, 205, 110),
    avatars: PASTELS,
};

/// «Неоморфизм» — мягкие монохромные поверхности с малым контрастом.
const NEUMORPH: Palette = Palette {
    dark: false,
    bg: Color32::from_rgb(229, 233, 238),
    sidebar: Color32::from_rgb(232, 236, 241),
    panel: Color32::from_rgb(235, 239, 244),
    field: Color32::from_rgb(225, 230, 236),
    hover: Color32::from_rgb(219, 225, 232),
    selected: Color32::from_rgb(213, 220, 228),
    text: Color32::from_rgb(58, 68, 80),
    text_dim: Color32::from_rgb(98, 109, 122),
    text_muted: Color32::from_rgb(140, 150, 162),
    accent: Color32::from_rgb(116, 133, 152),
    accent_hover: Color32::from_rgb(99, 116, 135),
    on_accent: Color32::from_rgb(248, 250, 252),
    out_bubble: Color32::from_rgb(116, 133, 152),
    in_bubble: Color32::from_rgb(240, 244, 248),
    out_meta: faint(248, 250, 252, 175),
    out_meta_dim: faint(248, 250, 252, 125),
    online: Color32::from_rgb(86, 158, 126),
    line: Color32::from_rgb(213, 220, 228),
    danger: Color32::from_rgb(182, 92, 96),
    warn: Color32::from_rgb(158, 130, 72),
    avatars: PASTELS,
};

pub const THEMES: [ThemeDef; 10] = [
    ThemeDef {
        id: "iskra",
        pal: ISKRA,
    },
    ThemeDef {
        id: "day",
        pal: DAY,
    },
    ThemeDef {
        id: "graphite",
        pal: GRAPHITE,
    },
    ThemeDef {
        id: "ocean",
        pal: OCEAN,
    },
    ThemeDef {
        id: "sunset",
        pal: SUNSET,
    },
    ThemeDef {
        id: "forest",
        pal: FOREST,
    },
    ThemeDef {
        id: "mint",
        pal: MINT,
    },
    ThemeDef {
        id: "cocoa",
        pal: COCOA,
    },
    ThemeDef {
        id: "glass",
        pal: GLASS,
    },
    ThemeDef {
        id: "neumorph",
        pal: NEUMORPH,
    },
];

static CURRENT: RwLock<Palette> = RwLock::new(ISKRA);
static CURRENT_ID: RwLock<&'static str> = RwLock::new("iskra");

/// Идентификатор активной темы — нужен для специальной отрисовки.
pub fn id() -> &'static str {
    *CURRENT_ID.read().unwrap_or_else(|e| e.into_inner())
}

struct Transition {
    from: Palette,
    to: Palette,
    start: Instant,
}

static TRANSITION: RwLock<Option<Transition>> = RwLock::new(None);
static ANIMATIONS: AtomicBool = AtomicBool::new(true);

const FADE: f32 = 0.30;

/// Плавное замедление в конце — как у системных окон macOS.
pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

/// Смешивает два цвета, включая прозрачность.
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(
        f(a.r(), b.r()),
        f(a.g(), b.g()),
        f(a.b(), b.b()),
        f(a.a(), b.a()),
    )
}

/// Копия цвета с другой прозрачностью (0..1).
pub fn with_alpha(c: Color32, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(
        c.r(),
        c.g(),
        c.b(),
        (a.clamp(0.0, 1.0) * 255.0).round() as u8,
    )
}

fn sample_transition() -> Option<(Palette, Palette, f32)> {
    let guard = TRANSITION.read().unwrap_or_else(|e| e.into_inner());
    let tr = guard.as_ref()?;
    let t = (tr.start.elapsed().as_secs_f32() / FADE).clamp(0.0, 1.0);
    if t >= 1.0 {
        drop(guard);
        *TRANSITION.write().unwrap_or_else(|e| e.into_inner()) = None;
        return None;
    }
    Some((tr.from, tr.to, t))
}

/// Текущая палитра. Во время смены темы цвета плавно смешиваются.
pub fn pal() -> Palette {
    if let Some((from, to, t)) = sample_transition() {
        return Palette::blend(&from, &to, ease_out(t));
    }
    *CURRENT.read().unwrap_or_else(|e| e.into_inner())
}

pub fn is_animating() -> bool {
    sample_transition().is_some()
}

/// Включены ли плавные переходы (переключатель в настройках).
pub fn animations_on() -> bool {
    ANIMATIONS.load(Ordering::Relaxed)
}

/// Анимация «вкл/выкл» с учётом общего переключателя анимаций.
pub fn anim_bool(ctx: &Context, id: egui::Id, value: bool, time: f32) -> f32 {
    if animations_on() {
        ctx.animate_bool_with_time(id, value, time)
    } else if value {
        1.0
    } else {
        0.0
    }
}

/// Кадровое обновление: пока идёт смена темы, перекрашиваем и виджеты egui.
pub fn tick(ctx: &Context) {
    if is_animating() {
        sync_visuals(ctx);
        ctx.request_repaint();
    }
}

pub fn theme_exists(id: &str) -> bool {
    THEMES.iter().any(|t| t.id == id)
}

fn shadow_color(alpha: u8) -> Color32 {
    Color32::from_black_alpha(if pal().dark { alpha } else { alpha / 3 })
}

/// Мягкая подсветка под курсором (на светлой теме — затемнение).
pub fn veil() -> Color32 {
    if pal().dark {
        Color32::from_white_alpha(26)
    } else {
        Color32::from_black_alpha(16)
    }
}

/// Едва заметная плашка: разделители дат, статусы.
pub fn wash() -> Color32 {
    if pal().dark {
        Color32::from_white_alpha(9)
    } else {
        Color32::from_black_alpha(7)
    }
}

/// Декоративное свечение на больших поверхностях.
pub fn glow() -> Color32 {
    if pal().dark {
        Color32::from_white_alpha(7)
    } else {
        Color32::from_black_alpha(6)
    }
}

pub fn glow_soft() -> Color32 {
    if pal().dark {
        Color32::from_white_alpha(5)
    } else {
        Color32::from_black_alpha(4)
    }
}

/// Индивидуальный мягкий фон каждой темы под панелями переписки.
pub fn backdrop(p: &Painter, rect: Rect, enabled: bool) {
    if !enabled {
        return;
    }
    let glass = id() == "glass";
    // У каждой темы свой заранее подготовленный фон с плавными переходами.
    if let Some(tex) = p.ctx().data(|d| {
        d.get_temp::<egui::TextureHandle>(egui::Id::new(("iskra_theme_bg", id())))
    }) {
        p.image(
            tex.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, egui::pos2(1.0, 1.0)),
            Color32::WHITE,
        );
        return;
    }
    let (c1, c2, strength): ((u8, u8, u8), (u8, u8, u8), f32) = match id() {
        "iskra" => ((255, 138, 43), (150, 74, 30), 0.35),
        "day" => ((240, 186, 112), (200, 150, 90), 0.30),
        "graphite" => ((180, 190, 202), (130, 140, 154), 0.25),
        "ocean" => ((79, 184, 255), (40, 110, 190), 0.40),
        "sunset" => ((255, 111, 94), (170, 70, 90), 0.40),
        "forest" => ((86, 201, 138), (40, 130, 96), 0.35),
        "mint" => ((32, 158, 135), (110, 180, 170), 0.30),
        "cocoa" => ((214, 158, 102), (130, 90, 60), 0.35),
        "glass" => ((72, 148, 210), (96, 92, 190), 3.0),
        "neumorph" => ((190, 200, 212), (160, 172, 188), 0.25),
        _ => ((180, 190, 200), (140, 150, 160), 0.25),
    };
    let glows = [
        (
            egui::pos2(rect.left() + rect.width() * 0.18, rect.top() + rect.height() * 0.16),
            rect.width() * if glass { 0.42 } else { 0.55 },
            c1,
        ),
        (
            egui::pos2(rect.right() - rect.width() * 0.14, rect.bottom() - rect.height() * 0.12),
            rect.width() * if glass { 0.38 } else { 0.48 },
            c2,
        ),
    ];
    for (center, radius, (r, g, b)) in glows {
        for i in (1..=64).rev() {
            let t = i as f32 / 64.0;
            let alpha = ((1.0 - t) * strength * 3.0) as u8;
            if alpha > 0 {
                p.circle_filled(center, radius * t, Color32::from_rgba_unmultiplied(r, g, b, alpha));
            }
        }
    }
}

/// Мягкая «выдавленная» поверхность для темы «Неоморфизм».
pub fn soft_surface(p: &Painter, rect: Rect, rounding: f32) {
    if id() == "neumorph" {
        p.rect_filled(rect.translate(Vec2::new(-1.5, -1.5)), rounding, Color32::from_white_alpha(90));
        p.rect_filled(rect.translate(Vec2::new(1.5, 1.5)), rounding, Color32::from_black_alpha(32));
    } else if id() == "glass" {
        // Матовое стекло: одна ровная полупрозрачная заливка и тонкая рамка.
        // Никаких бликов-полос по кромкам — они давали «вафельную» сетку.
        p.rect_filled(rect, rounding, Color32::from_white_alpha(10));
        p.rect_stroke(rect, rounding, Stroke::new(1.0_f32, Color32::from_white_alpha(28)));
    }
}

pub fn window_shadow() -> egui::epaint::Shadow {
    egui::epaint::Shadow {
        offset: Vec2::new(0.0, 12.0),
        blur: 36.0,
        spread: 0.0,
        color: shadow_color(150),
    }
}

// ---------------------------------------------------------------- шрифты

pub fn bold() -> FontFamily {
    FontFamily::Name("iskra-bold".into())
}

/// Самый жирный вариант — для логотипа и крупных заголовков.
pub fn heavy() -> FontFamily {
    FontFamily::Name("iskra-heavy".into())
}

/// Onest (SIL OFL) вшит в программу: один и тот же вид на любой системе.
const ONEST_REGULAR: &[u8] = include_bytes!("../assets/fonts/Onest-Regular.ttf");
const ONEST_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Onest-SemiBold.ttf");
const ONEST_BOLD: &[u8] = include_bytes!("../assets/fonts/Onest-Bold.ttf");

fn read_first(paths: &[&str]) -> Option<Vec<u8>> {
    for p in paths {
        if let Ok(bytes) = std::fs::read(p) {
            return Some(bytes);
        }
    }
    None
}

/// Загружает шрифты и базовые отступы. Цвета ставятся отдельно, в `apply`.
pub fn setup(ctx: &Context) {
    let mut fonts = FontDefinitions::default();

    fonts
        .font_data
        .insert("iskra-ui".to_owned(), FontData::from_owned(ONEST_REGULAR.to_vec()));
    fonts.font_data.insert(
        "iskra-bold-font".to_owned(),
        FontData::from_owned(ONEST_SEMIBOLD.to_vec()),
    );
    fonts.font_data.insert(
        "iskra-heavy-font".to_owned(),
        FontData::from_owned(ONEST_BOLD.to_vec()),
    );
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        fonts
            .families
            .entry(family)
            .or_default()
            .insert(0, "iskra-ui".to_owned());
    }

    let fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    // Эмодзи: цветной Segoe UI Emoji (отрисовывается контуром) + символы (✓ и т.п.)
    let has_emoji = if let Some(bytes) = read_first(&["C:/Windows/Fonts/seguiemj.ttf"]) {
        fonts
            .font_data
            .insert("iskra-emoji".to_owned(), FontData::from_owned(bytes));
        true
    } else {
        false
    };
    let has_symbols = if let Some(bytes) = read_first(&["C:/Windows/Fonts/seguisym.ttf"]) {
        fonts
            .font_data
            .insert("iskra-symbol".to_owned(), FontData::from_owned(bytes));
        true
    } else {
        false
    };

    // Полужирный и жирный наборы: Onest + запасные шрифты для символов.
    let mut bold_family: Vec<String> = vec!["iskra-bold-font".to_owned()];
    bold_family.extend(fallback.clone());
    if has_emoji {
        bold_family.insert(bold_family.len().min(2), "iskra-emoji".to_owned());
    }
    if has_symbols {
        bold_family.insert(bold_family.len().min(3), "iskra-symbol".to_owned());
    }
    fonts.families.insert(bold(), bold_family);

    let mut heavy_family: Vec<String> = vec!["iskra-heavy-font".to_owned()];
    heavy_family.extend(fallback.clone());
    if has_emoji {
        heavy_family.insert(heavy_family.len().min(2), "iskra-emoji".to_owned());
    }
    if has_symbols {
        heavy_family.insert(heavy_family.len().min(3), "iskra-symbol".to_owned());
    }
    fonts.families.insert(heavy(), heavy_family);
    {
        let prop = fonts
            .families
            .entry(FontFamily::Proportional)
            .or_default();
        // Сразу после основного шрифта: эмодзи, затем символы (✓ и т.п.).
        if has_emoji && !prop.iter().any(|f| f == "iskra-emoji") {
            prop.insert(prop.len().min(1), "iskra-emoji".to_owned());
        }
        if has_symbols && !prop.iter().any(|f| f == "iskra-symbol") {
            prop.insert(prop.len().min(2), "iskra-symbol".to_owned());
        }
    }
    ctx.set_fonts(fonts);

    let mut style = (*ctx.style()).clone();
    style.text_styles = [
        (
            egui::TextStyle::Body,
            FontId::new(15.0, FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Button,
            FontId::new(15.0, FontFamily::Proportional),
        ),
        (
            egui::TextStyle::Small,
            FontId::new(12.0, FontFamily::Proportional),
        ),
        (egui::TextStyle::Heading, FontId::new(22.0, bold())),
        (
            egui::TextStyle::Monospace,
            FontId::new(13.0, FontFamily::Monospace),
        ),
    ]
    .into();

    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    style.spacing.button_padding = Vec2::new(10.0, 7.0);
    style.spacing.scroll.bar_width = 6.0;
    style.spacing.scroll.floating = true;
    style.animation_time = 0.12;
    ctx.set_style(style);
}

/// Делает тему активной. Если `animate`, цвета перетекают друг в друга.
pub fn apply(ctx: &Context, id: &str, animate: bool) {
    let from = pal();
    let theme = THEMES.iter().find(|t| t.id == id).unwrap_or(&THEMES[0]);
    let target = theme.pal;
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = target;
    *CURRENT_ID.write().unwrap_or_else(|e| e.into_inner()) = theme.id;
    let animate = animate && ANIMATIONS.load(Ordering::Relaxed) && from != target;
    *TRANSITION.write().unwrap_or_else(|e| e.into_inner()) = if animate {
        Some(Transition {
            from,
            to: target,
            start: Instant::now(),
        })
    } else {
        None
    };
    sync_visuals(ctx);
}

/// Красит стандартные элементы egui (поля, меню, полосы прокрутки).
pub fn sync_visuals(ctx: &Context) {
    let c = pal();

    let mut style = (*ctx.style()).clone();
    let mut visuals = if c.dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.panel_fill = c.bg;
    visuals.window_fill = c.panel;
    visuals.extreme_bg_color = c.field;
    visuals.faint_bg_color = c.hover;
    visuals.override_text_color = Some(c.text);
    visuals.hyperlink_color = c.accent;
    visuals.selection.bg_fill = c.accent.gamma_multiply(if c.dark { 0.55 } else { 0.28 });
    visuals.selection.stroke = Stroke::new(1.0_f32, c.text);
    visuals.widgets.noninteractive.bg_fill = c.panel;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, c.line);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, c.text_dim);
    visuals.widgets.noninteractive.rounding = 10.0.into();
    visuals.widgets.inactive.bg_fill = c.field;
    visuals.widgets.inactive.weak_bg_fill = c.field;
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, c.text);
    visuals.widgets.inactive.rounding = 10.0.into();
    visuals.widgets.hovered.bg_fill = c.hover;
    visuals.widgets.hovered.weak_bg_fill = c.hover;
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, c.text);
    visuals.widgets.hovered.rounding = 10.0.into();
    visuals.widgets.active.bg_fill = c.selected;
    visuals.widgets.active.weak_bg_fill = c.selected;
    visuals.widgets.active.fg_stroke = Stroke::new(1.0_f32, c.text);
    visuals.widgets.active.rounding = 10.0.into();
    visuals.window_rounding = 16.0.into();
    visuals.menu_rounding = 12.0.into();
    visuals.window_shadow = window_shadow();
    visuals.popup_shadow = visuals.window_shadow;
    style.visuals = visuals;
    ctx.set_style(style);
}

pub fn set_animation(ctx: &Context, enabled: bool) {
    ANIMATIONS.store(enabled, Ordering::Relaxed);
    if !enabled {
        *TRANSITION.write().unwrap_or_else(|e| e.into_inner()) = None;
    }
    ctx.style_mut(|style| style.animation_time = if enabled { 0.12 } else { 0.0 });
    sync_visuals(ctx);
}

// ---------------------------------------------------------------- элементы

/// Инициалы для аватарки: «Дмитрий Ковалёв» -> «ДК».
pub fn initials(name: &str) -> String {
    let mut letters = Vec::new();
    for word in name.split_whitespace() {
        if let Some(ch) = word.chars().find(|c| c.is_alphabetic() || c.is_numeric()) {
            letters.push(ch);
            if letters.len() == 2 {
                break;
            }
        }
    }
    if letters.is_empty() {
        return "?".to_string();
    }
    letters
        .into_iter()
        .collect::<String>()
        .to_uppercase()
}

pub fn avatar_colors(idx: u8) -> Color32 {
    let avatars = pal().avatars;
    avatars[(idx as usize) % avatars.len()]
}

/// Круглая аватарка с инициалами и (опционально) точкой присутствия.
pub fn avatar(
    p: &Painter,
    center: Pos2,
    radius: f32,
    name: &str,
    color_idx: u8,
    online: Option<bool>,
) {
    let c = pal();
    let base = avatar_colors(color_idx);
    p.circle_filled(center, radius, base);
    // Пастельный круг и тёмная буква — как в макете.
    p.text(
        center,
        Align2::CENTER_CENTER,
        initials(name),
        FontId::new(radius * 0.78, bold()),
        Color32::from_rgb(26, 26, 26),
    );
    if let Some(is_online) = online {
        let dot = center + Vec2::new(radius * 0.72, radius * 0.72);
        p.circle_filled(dot, radius * 0.30 + 2.5, c.sidebar);
        p.circle_filled(
            dot,
            radius * 0.30,
            if is_online {
                c.online
            } else {
                c.text_muted.gamma_multiply(0.86)
            },
        );
    }
}

/// Искра — четырёхлучевая звезда из двух ромбов.
pub fn spark(p: &Painter, center: Pos2, r: f32, color: Color32) {
    let a = 0.24 * r;
    p.add(Shape::convex_polygon(
        vec![
            Pos2::new(center.x, center.y - r),
            Pos2::new(center.x + a, center.y),
            Pos2::new(center.x, center.y + r),
            Pos2::new(center.x - a, center.y),
        ],
        color,
        Stroke::NONE,
    ));
    p.add(Shape::convex_polygon(
        vec![
            Pos2::new(center.x - r, center.y),
            Pos2::new(center.x, center.y - a),
            Pos2::new(center.x + r, center.y),
            Pos2::new(center.x, center.y + a),
        ],
        color,
        Stroke::NONE,
    ));
}

/// Бумажный самолёт — символ отправки.
pub fn plane(p: &Painter, center: Pos2, size: f32, color: Color32) {
    let s = size;
    let left_wing = center + Vec2::new(-s * 0.52, -s * 0.24);
    let nose = center + Vec2::new(s * 0.58, -s * 0.52);
    let fold = center + Vec2::new(-s * 0.04, -s * 0.01);
    let bottom = center + Vec2::new(-s * 0.20, s * 0.54);
    p.add(Shape::convex_polygon(
        vec![left_wing, nose, fold],
        color,
        Stroke::NONE,
    ));
    p.add(Shape::convex_polygon(
        vec![left_wing, fold, bottom],
        color.gamma_multiply(0.78),
        Stroke::NONE,
    ));
}

/// Три полоски — меню слева вверху.
pub fn menu_icon(p: &Painter, center: Pos2, r: f32, color: Color32) {
    for i in -1..=1 {
        let y = center.y + i as f32 * r * 0.52;
        p.line_segment(
            [Pos2::new(center.x - r, y), Pos2::new(center.x + r, y)],
            Stroke::new(1.8_f32, color),
        );
    }
}

/// Значок настроек: классическая залитая шестерёнка с восемью зубьями.
pub fn gear_icon(p: &Painter, center: Pos2, r: f32, color: Color32) {
    p.circle_filled(center, r * 0.62, color);
    for i in 0..8 {
        let a = i as f32 * std::f32::consts::TAU / 8.0;
        let dir = Vec2::new(a.cos(), a.sin());
        p.line_segment(
            [center + dir * (r * 0.54), center + dir * (r * 0.98)],
            Stroke::new(2.4_f32, color),
        );
    }
    p.circle_filled(center, r * 0.24, pal().sidebar);
}

/// Скрепка — кнопка прикрепления файла. Две вложенные П-образные петли.
pub fn clip_icon(p: &Painter, center: Pos2, r: f32, color: Color32) {
    let u = |half: f32, bottom: f32, top: f32| {
        let mut pts = vec![
            center + Vec2::new(half, top),
            center + Vec2::new(half, bottom),
        ];
        for i in 0..=10 {
            let a = i as f32 * std::f32::consts::PI / 10.0;
            pts.push(center + Vec2::new(half * a.cos(), bottom + half * a.sin()));
        }
        pts.push(center + Vec2::new(-half, top));
        pts
    };
    p.add(Shape::line(u(r * 0.46, r * 0.30, -r * 0.90), Stroke::new(1.7_f32, color)));
    p.add(Shape::line(u(r * 0.18, r * 0.02, -r * 0.72), Stroke::new(1.3_f32, color)));
}

pub fn smile_icon(p: &Painter, center: Pos2, r: f32, color: Color32) {
    p.circle_stroke(center, r, Stroke::new(1.6_f32, color));
    p.circle_filled(center + Vec2::new(-r * 0.34, -r * 0.20), 1.4, color);
    p.circle_filled(center + Vec2::new(r * 0.34, -r * 0.20), 1.4, color);
    let mut pts = Vec::new();
    for i in 0..=14 {
        let t = i as f32 / 14.0;
        let angle = 0.62 + t * (std::f32::consts::PI - 1.24);
        pts.push(center + Vec2::new(angle.cos() * r * 0.48, angle.sin() * r * 0.48));
    }
    p.add(Shape::line(pts, Stroke::new(1.5_f32, color)));
}

pub fn search_icon(p: &Painter, center: Pos2, r: f32, color: Color32) {
    p.circle_stroke(
        center + Vec2::new(-r * 0.15, -r * 0.15),
        r * 0.62,
        Stroke::new(1.6_f32, color),
    );
    p.line_segment(
        [
            center + Vec2::new(r * 0.33, r * 0.33),
            center + Vec2::new(r * 0.85, r * 0.85),
        ],
        Stroke::new(1.8_f32, color),
    );
}

/// Крестик для закрытия панелей.
pub fn close_icon(p: &Painter, center: Pos2, r: f32, color: Color32) {
    p.line_segment(
        [
            center + Vec2::new(-r, -r),
            center + Vec2::new(r, r),
        ],
        Stroke::new(1.8_f32, color),
    );
    p.line_segment(
        [
            center + Vec2::new(r, -r),
            center + Vec2::new(-r, r),
        ],
        Stroke::new(1.8_f32, color),
    );
}

/// Обрезает текст по ширине, добавляя многоточие.
pub fn elide(ui: &Ui, text: &str, font: FontId, max_width: f32) -> String {
    if max_width <= 8.0 {
        return String::new();
    }
    let measure = |t: &str| {
        ui.fonts(|f| {
            f.layout_no_wrap(t.to_owned(), font.clone(), Color32::WHITE)
                .size()
                .x
        })
    };
    if measure(text) <= max_width {
        return text.to_owned();
    }
    let mut out = String::new();
    for ch in text.chars() {
        let candidate = format!("{}{}…", out, ch);
        if measure(&candidate) > max_width {
            break;
        }
        out.push(ch);
    }
    format!("{}…", out.trim_end())
}

/// Акцентная кнопка во всю ширину.
pub fn primary_button(ui: &mut Ui, label: &str, height: f32, enabled: bool) -> Response {
    let width = ui.available_width();
    primary_button_w(ui, label, width, height, enabled)
}

pub fn primary_button_w(
    ui: &mut Ui,
    label: &str,
    width: f32,
    height: f32,
    enabled: bool,
) -> Response {
    let c = pal();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let hover = anim_bool(
        ui.ctx(),
        ui.id().with(("primary_hover", label)),
        resp.hovered(),
        0.14,
    );
    let down = anim_bool(
        ui.ctx(),
        ui.id().with(("primary_down", label)),
        resp.is_pointer_button_down_on(),
        0.07,
    );
    let fill = if !enabled {
        c.field
    } else {
        let base = mix(c.accent, c.accent_hover, hover);
        mix(base, c.text, down * 0.10)
    };
    // Лёгкое «дыхание» при наведении и сжатие при нажатии, как в macOS.
    let k = 1.0 + 0.012 * hover - 0.018 * down;
    let draw = Rect::from_center_size(rect.center(), rect.size() * k);
    ui.painter().rect_filled(draw, 13.0, fill);
    ui.painter().text(
        draw.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::new(14.0 * k, bold()),
        if enabled { c.on_accent } else { c.text_muted },
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Кнопка со спокойным фоном.
pub fn soft_button(ui: &mut Ui, label: &str, height: f32) -> Response {
    let c = pal();
    let width = ui.available_width();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());
    let hover = anim_bool(
        ui.ctx(),
        ui.id().with(("soft_hover", label)),
        resp.hovered(),
        0.14,
    );
    let fill = mix(c.field, c.hover, hover);
    ui.painter().rect_filled(rect, 12.0, fill);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        label,
        FontId::new(14.0, bold()),
        c.text,
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Текстовая кнопка-ссылка.
pub fn link_button(ui: &mut Ui, label: &str, color: Color32) -> Response {
    let galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        FontId::new(13.0, bold()),
        color,
    );
    let size = galley.size();
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hover = anim_bool(
        ui.ctx(),
        ui.id().with(("link_hover", label)),
        resp.hovered(),
        0.14,
    );
    ui.painter().galley(
        rect.min,
        galley,
        mix(color, color.gamma_multiply(1.22), hover),
    );
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Полупрозрачная плашка с текстом (для разделителей дат).
pub fn chip(ui: &mut Ui, text: &str) {
    if text.is_empty() {
        return;
    }
    let c = pal();
    let font = FontId::new(11.0, bold());
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, c.text_dim);
    let text_size = galley.size();
    let pill_size = Vec2::new(text_size.x + 20.0, text_size.y + 7.0);
    let full_width = ui.available_width();
    let (row, _) = ui.allocate_exact_size(Vec2::new(full_width, pill_size.y), Sense::hover());
    let pill = Rect::from_center_size(row.center(), pill_size);
    ui.painter().rect_filled(pill, pill_size.y * 0.5, wash());
    ui.painter().galley(
        egui::pos2(
            pill.center().x - text_size.x * 0.5,
            pill.center().y - text_size.y * 0.5,
        ),
        galley,
        c.text_dim,
    );
}

/// Плашка со светодиодом и текстом (состояние сервера/соединения).
pub fn status_pill(ui: &mut Ui, dot: Color32, text: &str) {
    let c = pal();
    let font = FontId::new(11.5, FontFamily::Proportional);
    let galley = ui
        .painter()
        .layout_no_wrap(text.to_owned(), font, c.text_dim);
    let text_size = galley.size();
    let pill_size = Vec2::new(text_size.x + 34.0, 23.0);
    let full_width = ui.available_width();
    let (row, _) = ui.allocate_exact_size(Vec2::new(full_width, pill_size.y), Sense::hover());
    let pill = Rect::from_center_size(row.center(), pill_size);
    ui.painter().rect_filled(pill, pill_size.y * 0.5, wash());
    ui.painter()
        .circle_filled(egui::pos2(pill.left() + 11.0, pill.center().y), 3.5, dot);
    ui.painter().galley(
        egui::pos2(pill.left() + 22.0, pill.center().y - text_size.y * 0.5),
        galley,
        c.text_dim,
    );
}
