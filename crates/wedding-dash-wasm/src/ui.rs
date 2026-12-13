//! Canvas drawing helpers + shared screens (options, shop, help, scores).

use crate::state::{App, Lang, Screen, W, H};
use web_sys::CanvasRenderingContext2d;

pub const FONT_SCRIPT: &str = "'Allura','Monotype Corsiva',cursive";
pub const FONT_COMIC: &str = "'Comic Neue','Comic Sans MS',cursive";
pub const FONT_ARIAL: &str = "Arial,Helvetica,sans-serif";

thread_local! {
    static FONT_METRICS: std::cell::RefCell<std::collections::HashMap<String, crate::assets::FontMetrics>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

pub fn set_font_metrics(m: std::collections::HashMap<String, crate::assets::FontMetrics>) {
    FONT_METRICS.with(|cell| *cell.borrow_mut() = m);
}

/// Exact advance width from the .mvec metrics for the mapped font family,
/// or None when unavailable (caller falls back to canvas measureText).
/// Glyphs missing (or placeholder .notdef) in the requested face resolve
/// to the default Arial face, mirroring the relayout fallback in
/// FUN_0047d8c0 (missing glyph -> break run -> default font run).
fn mvec_width(family: &str, size: f64, s: &str) -> Option<f64> {
    let key = if family == FONT_SCRIPT {
        "monotype_corsiva"
    } else if family == FONT_COMIC {
        "comic_book"
    } else if family == FONT_ARIAL {
        "arial"
    } else {
        return None;
    };
    FONT_METRICS.with(|cell| {
        let m = cell.borrow();
        let fm = m.get(key)?;
        let arial = m.get("arial");
        let mut total = 0.0;
        for ch in crate::assets::normalize_accents(s).chars() {
            let cp = ch as u32;
            // composed glyph (base + spacing accent in the same face):
            // advance is the base letter's
            if let Some((base, _, _, _)) = decompose_accent(cp) {
                if !fm.placeholder.contains(&cp) || !fm.adv.contains_key(&cp) {
                    if fm.adv.contains_key(&base) && !fm.placeholder.contains(&base) {
                        total += fm.adv[&base] as f64 * fm.glyph_scale(size);
                        continue;
                    }
                }
            }
            // per-face run scale (FUN_0047d690): fallback glyphs use the
            // default face's own (ascent+descent) normalization
            let (adv, scale) = if fm.adv.contains_key(&cp) && !fm.placeholder.contains(&cp) {
                (fm.adv.get(&cp).copied().unwrap_or(fm.space_adv), fm.glyph_scale(size))
            } else if let Some(a) = arial.filter(|a| a.adv.contains_key(&cp) && !a.placeholder.contains(&cp)) {
                (a.adv.get(&cp).copied().unwrap_or(a.space_adv), a.glyph_scale(size))
            } else {
                (fm.space_adv, fm.glyph_scale(size))
            };
            total += adv as f64 * scale;
        }
        Some(total)
    })
}
pub const BURGUNDY: &str = "#6a0047";
pub const DARK_PURPLE: &str = "#4c1736";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BtnKind {
    GoldSmall,
    GoldLong,
    PurpleLong,
    PurpleSmall,
    GoldWide,
}

impl BtnKind {
    fn images(&self, state: BtnState) -> [&'static str; 3] {
        match (self, state) {
            (BtnKind::GoldSmall, BtnState::Normal) => ["buttons/BTNgold_Idle.png", "buttons/BTNgold_Down.png", "buttons/BTNgold_HL.png"],
            (BtnKind::GoldSmall, BtnState::Pressed) => ["buttons/BTNgold_Down.png", "buttons/BTNgold_Down.png", "buttons/BTNgold_HL.png"],
            (BtnKind::GoldSmall, BtnState::Hover) => ["buttons/BTNgold_HL.png", "buttons/BTNgold_Down.png", "buttons/BTNgold_HL.png"],
            (BtnKind::GoldLong, BtnState::Normal) => ["buttons/buttonup.png", "buttons/buttondown.png", "buttons/buttonrollover.png"],
            (BtnKind::GoldLong, BtnState::Pressed) => ["buttons/buttondown.png", "buttons/buttondown.png", "buttons/buttonrollover.png"],
            (BtnKind::GoldLong, BtnState::Hover) => ["buttons/buttonrollover.png", "buttons/buttondown.png", "buttons/buttonrollover.png"],
            (BtnKind::PurpleLong, BtnState::Normal) => ["buttons/highscores_btn_purp_idle.png", "buttons/highscores_btn_purp_down.png", "buttons/highscores_btn_purp_hl.png"],
            (BtnKind::PurpleLong, BtnState::Pressed) => ["buttons/highscores_btn_purp_down.png", "buttons/highscores_btn_purp_down.png", "buttons/highscores_btn_purp_hl.png"],
            (BtnKind::PurpleLong, BtnState::Hover) => ["buttons/highscores_btn_purp_hl.png", "buttons/highscores_btn_purp_down.png", "buttons/highscores_btn_purp_hl.png"],
            (BtnKind::PurpleSmall, BtnState::Normal) => ["buttons/highscores_btn_purp_idle.png", "buttons/highscores_btn_purp_down.png", "buttons/highscores_btn_purp_hl.png"],
            (BtnKind::PurpleSmall, BtnState::Pressed) => ["buttons/highscores_btn_purp_down.png", "buttons/highscores_btn_purp_down.png", "buttons/highscores_btn_purp_hl.png"],
            (BtnKind::PurpleSmall, BtnState::Hover) => ["buttons/highscores_btn_purp_hl.png", "buttons/highscores_btn_purp_down.png", "buttons/highscores_btn_purp_hl.png"],
            (BtnKind::GoldWide, BtnState::Normal) => ["buttons/btn_idle_long.png", "buttons/btn_down_long.png", "buttons/btn_hl_long.png"],
            (BtnKind::GoldWide, BtnState::Pressed) => ["buttons/btn_down_long.png", "buttons/btn_down_long.png", "buttons/btn_hl_long.png"],
            (BtnKind::GoldWide, BtnState::Hover) => ["buttons/btn_hl_long.png", "buttons/btn_down_long.png", "buttons/btn_hl_long.png"],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BtnState {
    Normal,
    Hover,
    Pressed,
}

pub fn in_rect(p: (f64, f64), x: f64, y: f64, w: f64, h: f64) -> bool {
    p.0 >= x && p.0 <= x + w && p.1 >= y && p.1 <= y + h
}

pub fn draw_image(ctx: &CanvasRenderingContext2d, app: &App, path: &str, x: f64, y: f64) {
    if let Some(img) = app.assets.image(path) {
        let w = img.width() as f64;
        let h = img.height() as f64;
        let _ = ctx.draw_image_with_image_bitmap_and_dw_and_dh(&img, x, y, w, h);
    } else {
        app.assets.request(path);
    }
}

pub fn draw_image_rect(
    ctx: &CanvasRenderingContext2d,
    app: &App,
    path: &str,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
) {
    if let Some(img) = app.assets.image(path) {
        let _ = ctx.draw_image_with_image_bitmap_and_dw_and_dh(&img, x, y, w, h);
    } else {
        app.assets.request(path);
    }
}

/// Draw a sprite-sheet sub-rectangle.
pub fn draw_image_src(
    ctx: &CanvasRenderingContext2d,
    app: &App,
    path: &str,
    sx: f64,
    sy: f64,
    sw: f64,
    sh: f64,
    dx: f64,
    dy: f64,
    dw: f64,
    dh: f64,
) {
    if let Some(img) = app.assets.image(path) {
        let _ = ctx.draw_image_with_image_bitmap_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
            &img, sx, sy, sw, sh, dx, dy, dw, dh,
        );
    } else {
        app.assets.request(path);
    }
}

/// Draw an animation (ZXML sequence) with its registration point at (x, y).
/// `flip` mirrors horizontally around the anchor.
/// Returns (frame w, h) if drawn.
pub fn draw_anim(
    ctx: &CanvasRenderingContext2d,
    app: &App,
    anim_path: &str,
    x: f64,
    y: f64,
    t_ms: f64,
    flip: bool,
) -> Option<(f64, f64)> {
    draw_anim_ex(ctx, app, anim_path, x, y, t_ms, flip, 0.0)
}

/// Same as draw_anim with an explicit frame delay (ms); 0 = anim default.
/// Used for the DoAnim delay jitter (FUN_00462790: delay ±10ms cycle).
#[allow(clippy::too_many_arguments)]
pub fn draw_anim_ex(
    ctx: &CanvasRenderingContext2d,
    app: &App,
    anim_path: &str,
    x: f64,
    y: f64,
    t_ms: f64,
    flip: bool,
    delay_override: f64,
) -> Option<(f64, f64)> {
    let anim = app.assets.anim(anim_path)?;
    if anim.frames.is_empty() || anim.seq.is_empty() || anim.sheet.is_none() {
        return None;
    }
    let delay = if delay_override > 0.0 { delay_override } else { anim.delay.max(1) as f64 };
    let step = ((t_ms / delay) as i64).rem_euclid(anim.seq.len() as i64) as usize;
    let frame_idx = (anim.seq[step] - 1).clamp(0, anim.frames.len() as i64 - 1) as usize;
    let fr = &anim.frames[frame_idx];
    let sheet = anim.sheet.clone().unwrap();
    if flip {
        ctx.save();
        ctx.translate(x, y).ok()?;
        ctx.scale(-1.0, 1.0).ok()?;
        draw_image_src(
            ctx, app, &sheet,
            fr.x as f64, fr.y as f64, fr.w as f64, fr.h as f64,
            -(fr.w - fr.regx) as f64, -(fr.regy) as f64, fr.w as f64, fr.h as f64,
        );
        ctx.restore();
        Some((fr.w as f64, fr.h as f64))
    } else {
        draw_image_src(
            ctx, app, &sheet,
            fr.x as f64, fr.y as f64, fr.w as f64, fr.h as f64,
            x - fr.regx as f64, y - fr.regy as f64, fr.w as f64, fr.h as f64,
        );
        Some((fr.w as f64, fr.h as f64))
    }
}

pub fn anim_frame_size(app: &App, anim_path: &str) -> (f64, f64, f64, f64) {
    // (w, h, regx, regy) of first frame
    if let Some(a) = app.assets.anim(anim_path) {
        if let Some(f) = a.frames.first() {
            return (f.w as f64, f.h as f64, f.regx as f64, f.regy as f64);
        }
    }
    (0.0, 0.0, 0.0, 0.0)
}

fn draw_button_image(
    ctx: &CanvasRenderingContext2d,
    app: &App,
    kind: BtnKind,
    state: BtnState,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
) {
    let imgs = kind.images(state);
    let path = imgs[0];
    // 3-slice horizontal stretch
    if let Some(img) = app.assets.image(path) {
        let iw = img.width() as f64;
        let ih = img.height() as f64;
        let cap = (iw * 0.25).min(w * 0.4);
        let _ = ctx.draw_image_with_image_bitmap_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
            &img, 0.0, 0.0, cap * (iw / iw), ih, x, y, cap, h,
        );
        let _ = ctx.draw_image_with_image_bitmap_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
            &img, cap, 0.0, iw - 2.0 * cap, ih, x + cap, y, (w - 2.0 * cap).max(1.0), h,
        );
        let _ = ctx.draw_image_with_image_bitmap_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
            &img, iw - cap, 0.0, cap, ih, x + w - cap, y, cap, h,
        );
    } else {
        app.assets.request(path);
        ctx.set_fill_style_str("#d9a441");
        ctx.fill_rect(x, y, w, h);
    }
}

/// Draw a button; returns true on the frame it is clicked (release inside).
/// Disabled button rendering (TButton flag 0x100 cleared): normal art
/// darkened, no hover/press/click behavior.
pub fn draw_button_disabled(
    ctx: &CanvasRenderingContext2d,
    app: &App,
    rect: (f64, f64, f64, f64),
    label: &str,
    kind: BtnKind,
) {
    let (x, y, w, h) = rect;
    draw_button_image(ctx, app, kind, BtnState::Normal, x, y, w, h);
    ctx.set_fill_style_str("rgba(24,16,16,0.5)");
    ctx.fill_rect(x, y, w, h);
    let vbonus = match kind {
        BtnKind::PurpleLong | BtnKind::PurpleSmall => 24.0 * 0.06,
        _ => 0.0,
    };
    let tw = mvec_width(FONT_SCRIPT, 24.0, label).unwrap_or(0.0);
    if tw > 0.0 {
        draw_mvec_word(ctx, FONT_SCRIPT, 24.0, &format!("24px {}", FONT_SCRIPT), label, x + (w - tw) / 2.0, y + h / 2.0 + 24.0 * 0.35 + vbonus, "#6a5a52");
    } else {
        ctx.set_font(&format!("24px {}", FONT_SCRIPT));
        ctx.set_text_align("center");
        ctx.set_text_baseline("middle");
        ctx.set_fill_style_str("#6a5a52");
        let _ = ctx.fill_text(label, x + w / 2.0, y + h / 2.0 + vbonus);
        ctx.set_text_align("left");
        ctx.set_text_baseline("alphabetic");
    }
}

pub fn button(
    ctx: &CanvasRenderingContext2d,
    app: &App,
    rect: (f64, f64, f64, f64),
    label: &str,
    kind: BtnKind,
    font_size: f64,
    font_family: &str,
    text_color: &str,
) -> bool {
    let (x, y, w, h) = rect;
    let hover = in_rect(app.hover, x, y, w, h);
    // pressed visual requires the capture (press started on this button)
    let pressed = app.mouse_down && hover && app.down_pos.map(|d| in_rect(d, x, y, w, h)).unwrap_or(false);
    let state = if pressed {
        BtnState::Pressed
    } else if hover {
        BtnState::Hover
    } else {
        BtnState::Normal
    };
    draw_button_image(ctx, app, kind, state, x, y, w, h);
    // shrink the label font if it would overflow the button (e.g. long FR strings)
    let mut fs = font_size;
    let tw = mvec_width(font_family, fs, label).unwrap_or_else(|| {
        ctx.set_font(&format!("{}px {}", fs, font_family));
        text_w(ctx, label)
    });
    if tw > w - 14.0 && tw > 0.0 {
        fs = (fs * (w - 14.0) / tw).clamp(9.0, font_size);
    }
    let dy = if pressed { 1.0 } else { 0.0 };
    // purple art buttons: original captures (main menu + hiscore view)
    // put the label ink ~0..+3px below pill center at the generic
    // baseline; a small +0.06*size matches the original rendering
    let vbonus = match kind {
        BtnKind::PurpleLong | BtnKind::PurpleSmall => fs * 0.06,
        _ => 0.0,
    };
    let tw2 = mvec_width(font_family, fs, label).unwrap_or(tw * fs / font_size);
    let font_css = format!("{}px {}", fs, font_family);
    if !draw_mvec_word(ctx, font_family, fs, &font_css, label, x + (w - tw2) / 2.0, y + h / 2.0 + dy + fs * 0.35 + vbonus, text_color) {
        ctx.set_font(&font_css);
        ctx.set_text_align("center");
        ctx.set_text_baseline("middle");
        ctx.set_fill_style_str(text_color);
        let _ = ctx.fill_text(label, x + w / 2.0, y + h / 2.0 + dy + 1.0 + vbonus);
        ctx.set_text_align("left");
        ctx.set_text_baseline("alphabetic");
    }
    if hover && app.release.is_none() {
        // rollover sound handled by caller sites that need it
    }
    match app.release {
        // TButton slot13: fires on mouse-up only when the press started on
        // this button (captured state 0x10) and the release is inside.
        Some(p) if in_rect(p, x, y, w, h) && app.down_pos.map(|d| in_rect(d, x, y, w, h)).unwrap_or(false) => {
            app.sfx("audio/sfx/main_click.ogg");
            true
        }
        _ => false,
    }
}

pub fn script_button(
    ctx: &CanvasRenderingContext2d,
    app: &App,
    rect: (f64, f64, f64, f64),
    label: &str,
    kind: BtnKind,
) -> bool {
    button(ctx, app, rect, label, kind, 27.0, FONT_SCRIPT, "#1a1a1a")
}

#[derive(Clone, Default)]
struct Seg {
    text: String,
    bold: bool,
    italic: bool,
    size: Option<f64>,
    br: bool,
    center: bool,
}

fn parse_rich(text: &str) -> Vec<Seg> {
    let mut segs: Vec<Seg> = Vec::new();
    let mut bold = false;
    let mut italic = false;
    let mut size: Option<f64> = None;
    let mut center = false;
    let mut cur = String::new();
    let mut chars = text.chars().peekable();
    let push = |segs: &mut Vec<Seg>, cur: &mut String, bold: bool, italic: bool, size: Option<f64>, center: bool| {
        if !cur.is_empty() {
            segs.push(Seg {
                text: std::mem::take(cur),
                bold,
                italic,
                size,
                br: false,
                center,
            });
        }
    };
    while let Some(c) = chars.next() {
        if c == '<' {
            let mut tag = String::new();
            for c2 in chars.by_ref() {
                if c2 == '>' {
                    break;
                }
                tag.push(c2);
            }
            push(&mut segs, &mut cur, bold, italic, size, center);
            let t = tag.trim().to_lowercase();
            if t.starts_with('b') && !t.starts_with("br") {
                bold = !t.starts_with('/');
            } else if t == "/b" {
                bold = false;
            } else if t.starts_with('i') {
                italic = !t.starts_with('/');
            } else if t == "/i" {
                italic = false;
            } else if t.starts_with("br") {
                segs.push(Seg { br: true, ..Default::default() });
            } else if t.starts_with("center") {
                center = true;
            } else if t.starts_with("/center") {
                center = false;
            } else if t.starts_with("font") {
                if let Some(eq) = t.find("size") {
                    let vals: String = t[eq..].chars().filter(|c| c.is_ascii_digit()).collect();
                    if let Ok(v) = vals.parse::<f64>() {
                        size = Some(v);
                    }
                }
            } else if t.starts_with("/font") {
                size = None;
            }
            // other tags (a, u, ...) render their inner text only
        } else {
            cur.push(c);
        }
    }
    push(&mut segs, &mut cur, bold, italic, size, center);
    segs
}

/// Rich-text (subset of the original markup) with word wrap.
/// Returns the height consumed.
#[allow(clippy::too_many_arguments)]
pub fn rich_text(
    ctx: &CanvasRenderingContext2d,
    text: &str,
    x: f64,
    y: f64,
    max_w: f64,
    font_family: &str,
    font_size: f64,
    color: &str,
    align_center: bool,
) -> f64 {
    rich_text_box(ctx, text, x, y, max_w, 0.0, font_family, font_size, color, align_center, false)
}

#[derive(Clone)]
struct RichWord {
    text: String,
    font: String,
    fam: String,
    size: f64,
    space_before: bool,
    center: bool,
}

fn rich_word_measure(ctx: &CanvasRenderingContext2d, w: &RichWord) -> f64 {
    if let Some(mw) = mvec_width(&w.fam, w.size, &w.text) {
        return mw;
    }
    ctx.set_font(&w.font);
    text_w(ctx, &w.text)
}

fn rich_space_measure(ctx: &CanvasRenderingContext2d, w: &RichWord) -> f64 {
    if let Some(mw) = mvec_width(&w.fam, w.size, " ") {
        return mw;
    }
    ctx.set_font(&w.font);
    text_w(ctx, " ")
}

/// Tokenize + wrap rich text into lines (shared by rich_text_box and the
/// bubble-sizing measurement). Returns (lines, line_height).
fn wrap_rich_text(
    ctx: &CanvasRenderingContext2d,
    text: &str,
    max_w: f64,
    font_family: &str,
    font_size: f64,
) -> (Vec<Vec<RichWord>>, f64) {
    let segs = parse_rich(text);
    let mut words: Vec<RichWord> = Vec::new();
    words.push(RichWord { text: String::new(), font: String::new(), fam: String::new(), size: font_size, space_before: false, center: false });
    let mut pending_space = false;
    for seg in &segs {
        if seg.br {
            words.push(RichWord { text: "\n".into(), font: String::new(), fam: String::new(), size: font_size, space_before: false, center: seg.center });
            pending_space = false;
            continue;
        }
        let sz = seg.size.unwrap_or(font_size);
        let weight = if seg.bold { "700 " } else { "" };
        let style = if seg.italic { "italic " } else { "" };
        let font = format!("{}{}{}px {}", style, weight, sz, font_family);
        for (i, part) in seg.text.split_whitespace().enumerate() {
            if i > 0 || pending_space {
                words.push(RichWord { text: part.to_string(), font: font.clone(), fam: font_family.to_string(), size: sz, space_before: true, center: seg.center });
            } else if words.last().map(|w| w.text.is_empty()).unwrap_or(false) && words.len() == 1 {
                words.push(RichWord { text: part.to_string(), font: font.clone(), fam: font_family.to_string(), size: sz, space_before: false, center: seg.center });
            } else {
                words.push(RichWord { text: part.to_string(), font: font.clone(), fam: font_family.to_string(), size: sz, space_before: true, center: seg.center });
            }
            pending_space = false;
        }
        if seg.text.ends_with(' ') || seg.text.ends_with('\n') {
            pending_space = true;
        }
    }
    // layout lines: line height = (ascent+descent) em × size when .mvec
    // metrics are available (parser FUN_004b05d0 fields), else 1.28×size
    let line_h = {
        let key = if font_family == FONT_SCRIPT {
            "monotype_corsiva"
        } else if font_family == FONT_COMIC {
            "comic_book"
        } else if font_family == FONT_ARIAL {
            "arial"
        } else {
            ""
        };
        let em = if key.is_empty() {
            None
        } else {
            FONT_METRICS.with(|cell| cell.borrow().get(key).map(|fm| fm.line_em))
        };
        match em {
            // run scale normalizes (ascent+descent) to 0.8·size px, so
            // the line height is 0.8·size for every .mvec face
            Some(_) => font_size * 0.8,
            None => font_size * 1.28,
        }
    };
    let mut lines: Vec<Vec<RichWord>> = vec![Vec::new()];
    let mut line_w = 0.0f64;
    for w in words.iter() {
        if w.text == "\n" {
            lines.push(Vec::new());
            line_w = 0.0;
            continue;
        }
        if w.font.is_empty() {
            continue;
        }
        let tw = rich_word_measure(ctx, w);
        let sp = if w.space_before && !lines.last().unwrap().is_empty() {
            rich_space_measure(ctx, w)
        } else {
            0.0
        };
        if line_w + sp + tw > max_w && !lines.last().unwrap().is_empty() {
            lines.push(Vec::new());
            line_w = 0.0;
        }
        let sp2 = if w.space_before && !lines.last().unwrap().is_empty() {
            rich_space_measure(ctx, w)
        } else {
            0.0
        };
        line_w += sp2 + tw;
        lines.last_mut().unwrap().push(w.clone());
    }
    (lines, line_h)
}

/// Measured height (px) of rich text wrapped at max_w — used to size
/// speech/tutorial bubbles from the actual layout instead of estimating
/// from character counts.
pub fn rich_text_height(
    ctx: &CanvasRenderingContext2d,
    text: &str,
    max_w: f64,
    font_family: &str,
    font_size: f64,
) -> f64 {
    let (lines, line_h) = wrap_rich_text(ctx, text, max_w, font_family, font_size);
    lines.len() as f64 * line_h
}

/// Rich text in a fixed box: per-line <center> alignment (relayout align
/// bit 4 via tag override) and optional vertical centering (align bit 1,
/// as used by the dialog text sprites created with align=1).
/// Returns the text height consumed.
#[allow(clippy::too_many_arguments)]
pub fn rich_text_box(
    ctx: &CanvasRenderingContext2d,
    text: &str,
    x: f64,
    y: f64,
    max_w: f64,
    box_h: f64,
    font_family: &str,
    font_size: f64,
    color: &str,
    align_center: bool,
    valign_center: bool,
) -> f64 {
    ctx.set_fill_style_str(color);
    let (lines, line_h) = wrap_rich_text(ctx, text, max_w, font_family, font_size);
    let total_h = lines.len() as f64 * line_h;
    let mut yy = if valign_center && box_h > 0.0 {
        y + (box_h - total_h) / 2.0
    } else {
        y
    };
    let y0 = yy;
    for line in &lines {
        // FUN_0047b1b0: stop drawing lines past the sprite bounds height
        if box_h > 0.0 && yy > y + box_h {
            break;
        }
        // measure line
        let mut total = 0.0;
        let mut fonts_seen: Vec<String> = Vec::new();
        for w in line {
            ctx.set_font(&w.font);
            if w.space_before && total > 0.0 {
                total += rich_space_measure(ctx, w);
            }
            total += rich_word_measure(ctx, w);
            fonts_seen.push(w.font.clone());
        }
        let line_center = align_center || line.first().map(|w| w.center).unwrap_or(false);
        let mut xx = if line_center { x + ((max_w - total) / 2.0).max(0.0) } else { x };
        ctx.set_text_baseline("alphabetic");
        for w in line {
            ctx.set_font(&w.font);
            if w.space_before && xx > x {
                xx += rich_space_measure(ctx, w);
            }
            if !draw_mvec_word(ctx, &w.fam, w.size, &w.font, &w.text, xx, yy, color) {
                let _ = ctx.fill_text(&w.text, xx, yy);
            }
            xx += rich_word_measure(ctx, w);
        }
        yy += line_h;
    }
    let _ = y0;
    yy - y
}

pub fn text_w(ctx: &CanvasRenderingContext2d, s: &str) -> f64 {
    ctx.measure_text(s).map(|m| m.width()).unwrap_or(0.0)
}

/// Decompose a precomposed Latin-1 letter into (base, spacing-accent,
/// below-baseline, accent-x-scale) using accent glyphs the requested
/// face actually carries (e.g. Comic Book: ` ' ^ " ~ ,). Used when the
/// face's precomposed glyph is the placeholder .notdef, so accented
/// letters render in-face instead of falling back to Arial.
fn decompose_accent(cp: u32) -> Option<(u32, u32, bool, f64)> {
    // (grave, acute, circumflex, tilde, diaeresis) accent codepoints
    const G: u32 = 0x60;
    const A: u32 = 0x27;
    const C: u32 = 0x5e;
    const T: u32 = 0x7e;
    const D: u32 = 0x22;
    let (base, acc, below, xs) = match cp {
        0xC0 => (0x41, G, false, 1.0), 0xC1 => (0x41, A, false, 1.0),
        0xC2 => (0x41, C, false, 0.55), 0xC3 => (0x41, T, false, 1.0),
        0xC4 => (0x41, D, false, 1.0),
        0xC8 => (0x45, G, false, 1.0), 0xC9 => (0x45, A, false, 1.0),
        0xCA => (0x45, C, false, 0.55), 0xCB => (0x45, D, false, 1.0),
        0xCC => (0x49, G, false, 1.0), 0xCD => (0x49, A, false, 1.0),
        0xCE => (0x49, C, false, 0.55), 0xCF => (0x49, D, false, 1.0),
        0xD2 => (0x4f, G, false, 1.0), 0xD3 => (0x4f, A, false, 1.0),
        0xD4 => (0x4f, C, false, 0.55), 0xD5 => (0x4f, T, false, 1.0),
        0xD6 => (0x4f, D, false, 1.0),
        0xD9 => (0x55, G, false, 1.0), 0xDA => (0x55, A, false, 1.0),
        0xDB => (0x55, C, false, 0.55), 0xDC => (0x55, D, false, 1.0),
        0xDD => (0x59, A, false, 1.0),
        0xD1 => (0x4e, T, false, 1.0),
        0xC7 => (0x43, 0x2c, true, 1.0),
        0xE0 => (0x61, G, false, 1.0), 0xE1 => (0x61, A, false, 1.0),
        0xE2 => (0x61, C, false, 0.55), 0xE3 => (0x61, T, false, 1.0),
        0xE4 => (0x61, D, false, 1.0),
        0xE8 => (0x65, G, false, 1.0), 0xE9 => (0x65, A, false, 1.0),
        0xEA => (0x65, C, false, 0.55), 0xEB => (0x65, D, false, 1.0),
        0xEC => (0x69, G, false, 1.0), 0xED => (0x69, A, false, 1.0),
        0xEE => (0x69, C, false, 0.55), 0xEF => (0x69, D, false, 1.0),
        0xF2 => (0x6f, G, false, 1.0), 0xF3 => (0x6f, A, false, 1.0),
        0xF4 => (0x6f, C, false, 0.55), 0xF5 => (0x6f, T, false, 1.0),
        0xF6 => (0x6f, D, false, 1.0),
        0xF9 => (0x75, G, false, 1.0), 0xFA => (0x75, A, false, 1.0),
        0xFB => (0x75, C, false, 0.55), 0xFC => (0x75, D, false, 1.0),
        0xFD => (0x79, A, false, 1.0), 0xFF => (0x79, D, false, 1.0),
        0xF1 => (0x6e, T, false, 1.0),
        0xE7 => (0x63, 0x2c, true, 1.0),
        _ => return None,
    };
    Some((base, acc, below, xs))
}

/// Design-space ink bounds (minX, maxX, minY, maxY) of a glyph.
fn glyph_bbox(fm: &crate::assets::FontMetrics, cp: u32) -> Option<(f64, f64, f64, f64)> {
    let groups = fm.outlines.get(&cp)?;
    let mut minx = f64::INFINITY;
    let mut maxx = f64::NEG_INFINITY;
    let mut miny = f64::INFINITY;
    let mut maxy = f64::NEG_INFINITY;
    let mut touch = |px: f32, py: f32| {
        minx = minx.min(px as f64);
        maxx = maxx.max(px as f64);
        miny = miny.min(py as f64);
        maxy = maxy.max(py as f64);
    };
    for (_, segs) in groups {
        for seg in segs {
            match *seg {
                crate::assets::OutlineSeg::Move(px, py) | crate::assets::OutlineSeg::Line(px, py) => touch(px, py),
                crate::assets::OutlineSeg::Quad(cx, cy, px, py) => {
                    touch(cx, cy);
                    touch(px, py);
                }
            }
        }
    }
    if minx.is_finite() {
        Some((minx, maxx, miny, maxy))
    } else {
        None
    }
}

/// Draw one word with .mvec glyph outlines (Path2D fill, nonzero winding),
/// advancing by the exact .mvec advances. Returns false when no metrics
/// are available for the family (caller falls back to fillText).
#[allow(clippy::too_many_arguments)]
fn draw_mvec_word(
    ctx: &CanvasRenderingContext2d,
    fam: &str,
    size: f64,
    font_css: &str,
    text: &str,
    x0: f64,
    baseline: f64,
    text_color: &str,
) -> bool {
    let key = if fam == FONT_SCRIPT {
        "monotype_corsiva"
    } else if fam == FONT_COMIC {
        "comic_book"
    } else if fam == FONT_ARIAL {
        "arial"
    } else {
        return false;
    };
    FONT_METRICS.with(|cell| {
        let m = cell.borrow();
        let Some(fm) = m.get(key) else { return false };
        let arial = m.get("arial");
        let mut x = x0;
        let mut any = false;
        for ch in crate::assets::normalize_accents(text).chars() {
            let cp = ch as u32;
            // composed glyph: precomposed letter missing in this face but
            // base+spacing-accent present -> draw both in-face (accent
            // centered over the base ink, just above/below it)
            let lacking = fm.placeholder.contains(&cp) || !fm.adv.contains_key(&cp);
            if lacking {
                if let Some((base_cp, acc_cp, below, acc_xs)) = decompose_accent(cp) {
                    if fm.has_glyph(base_cp) && fm.has_glyph(acc_cp) {
                        let scale = fm.glyph_scale(size);
                        let base_sy = scale * fm.glyph_scale_map(base_cp);
                        let acc_sy = scale * fm.glyph_scale_map(acc_cp);
                        let adv = fm.adv.get(&base_cp).copied().unwrap_or(fm.space_adv) as f64 * scale;
                        let draw_groups = |ctx: &CanvasRenderingContext2d, groups: &Vec<(Option<[u8; 3]>, Vec<crate::assets::OutlineSeg>)>, ox: f64, oy: f64, accent: Option<(f64, f64, f64)>| {
                            for (color, segs) in groups {
                                let Ok(path) = web_sys::Path2d::new() else { continue };
                                let pt = |px: f32, py: f32| -> (f64, f64) {
                                    match accent {
                                        // ox holds the base-ink center (design units)
                                        Some((acx, shift_y, xs)) => (
                                            x + (ox + (px as f64 - acx) * xs) * scale,
                                            baseline + (py as f64 + shift_y) * acc_sy,
                                        ),
                                        None => (x + ox + px as f64 * scale, baseline + oy + py as f64 * base_sy),
                                    }
                                };
                                for seg in segs {
                                    match *seg {
                                        crate::assets::OutlineSeg::Move(px, py) => { let (sx, sy) = pt(px, py); path.move_to(sx, sy); }
                                        crate::assets::OutlineSeg::Line(px, py) => { let (sx, sy) = pt(px, py); path.line_to(sx, sy); }
                                        crate::assets::OutlineSeg::Quad(cx, cy, px, py) => {
                                            let (scx, scy) = pt(cx, cy);
                                            let (sx, sy) = pt(px, py);
                                            path.quadratic_curve_to(scx, scy, sx, sy);
                                        }
                                    }
                                }
                                match color {
                                    Some([r, g, b]) => ctx.set_fill_style_str(&format!("rgb({r},{g},{b})")),
                                    None => ctx.set_fill_style_str(text_color),
                                }
                                ctx.fill_with_path_2d(&path);
                            }
                            ctx.set_fill_style_str(text_color);
                        };
                        if let Some(groups) = fm.outlines.get(&base_cp) {
                            draw_groups(ctx, groups, 0.0, 0.0, None);
                        }
                        if let (Some((bx0, bx1, by0, by1)), Some((ax0, ax1, ay0, ay1))) =
                            (glyph_bbox(fm, base_cp), glyph_bbox(fm, acc_cp))
                        {
                            let bcx = (bx0 + bx1) / 2.0;
                            let acx = (ax0 + ax1) / 2.0;
                            let shift_y = if below {
                                by1 - ay0 + 400.0
                            } else {
                                by0 - ay1 - 600.0
                            };
                            let _ = acx;
                            if let Some(groups) = fm.outlines.get(&acc_cp) {
                                draw_groups(ctx, groups, bcx, 0.0, Some((acx, shift_y, acc_xs)));
                            }
                        }
                        any = true;
                        x += adv;
                        continue;
                    }
                }
            }
            // glyph resolution: requested face -> default Arial (relayout
            // fallback for missing/placeholder glyphs, e.g. Comic Book
            // Latin-1 letters) -> webfont fillText below
            let src = if fm.adv.contains_key(&cp) && !fm.placeholder.contains(&cp) {
                fm
            } else if let Some(a) = arial.filter(|a| a.adv.contains_key(&cp) && !a.placeholder.contains(&cp)) {
                a
            } else {
                fm
            };
            let scale = src.glyph_scale(size);
            let sy = scale * src.glyph_scale_map(cp);
            let adv = src.adv.get(&cp).copied().unwrap_or(src.space_adv) as f64 * scale;
            if let Some(groups) = src.outlines.get(&cp) {
                // outline coords are design-space screen coords (x right,
                // y DOWN from baseline — DX tessellator uses them directly)
                for (color, segs) in groups {
                    let Ok(path) = web_sys::Path2d::new() else { continue };
                    for seg in segs {
                        match *seg {
                            crate::assets::OutlineSeg::Move(px, py) => {
                                path.move_to(x + px as f64 * scale, baseline + py as f64 * sy);
                            }
                            crate::assets::OutlineSeg::Line(px, py) => {
                                path.line_to(x + px as f64 * scale, baseline + py as f64 * sy);
                            }
                            crate::assets::OutlineSeg::Quad(cx, cy, px, py) => {
                                path.quadratic_curve_to(
                                    x + cx as f64 * scale,
                                    baseline + cy as f64 * sy,
                                    x + px as f64 * scale,
                                    baseline + py as f64 * sy,
                                );
                            }
                        }
                    }
                    match color {
                        Some([r, g, b]) => ctx.set_fill_style_str(&format!("rgb({r},{g},{b})")),
                        None => ctx.set_fill_style_str(text_color),
                    }
                    ctx.fill_with_path_2d(&path);
                }
                ctx.set_fill_style_str(text_color);
                any = true;
            } else if ch != ' ' {
                // glyph missing from the font: webfont fallback for this char
                ctx.set_font(font_css);
                let _ = ctx.fill_text(&ch.to_string(), x, baseline);
                any = true;
            }
            x += adv;
        }
        any
    })
}

pub fn text_width(ctx: &CanvasRenderingContext2d, font: &str, s: &str) -> f64 {
    ctx.set_font(font);
    text_w(ctx, s)
}

/// Draw text left-aligned at (x, baseline) with .mvec glyph outlines.
/// Returns false when no metrics exist for the family.
pub fn draw_text_mvec_left(
    ctx: &CanvasRenderingContext2d,
    fam: &str,
    size: f64,
    color: &str,
    x: f64,
    y: f64,
    text: &str,
) -> bool {
    let font_css = format!("{}px {}", size, fam);
    draw_mvec_word(ctx, fam, size, &font_css, text, x, y, color)
}

/// Left-aligned text with .mvec glyphs when available, canvas fallback.
pub fn draw_text_left(
    ctx: &CanvasRenderingContext2d,
    fam: &str,
    size: f64,
    color: &str,
    x: f64,
    y: f64,
    text: &str,
) {
    if draw_text_mvec_left(ctx, fam, size, color, x, y, text) {
        return;
    }
    ctx.set_font(&format!("{}px {}", size, fam));
    ctx.set_fill_style_str(color);
    ctx.set_text_align("left");
    ctx.set_text_baseline("alphabetic");
    let _ = ctx.fill_text(text, x, y);
}

/// Right-aligned text with .mvec glyphs when available, canvas fallback.
pub fn draw_text_right(
    ctx: &CanvasRenderingContext2d,
    fam: &str,
    size: f64,
    color: &str,
    right_x: f64,
    y: f64,
    text: &str,
) {
    if let Some(w) = mvec_width(fam, size, text) {
        if draw_text_mvec_left(ctx, fam, size, color, right_x - w, y, text) {
            return;
        }
    }
    ctx.set_font(&format!("{}px {}", size, fam));
    ctx.set_fill_style_str(color);
    ctx.set_text_align("right");
    ctx.set_text_baseline("alphabetic");
    let _ = ctx.fill_text(text, right_x, y);
    ctx.set_text_align("left");
}

pub fn draw_centered_text(
    ctx: &CanvasRenderingContext2d,
    text: &str,
    cx: f64,
    y_baseline: f64,
    font: &str,
    color: &str,
) {
    // .mvec path: parse size + family from the CSS font string, measure
    // with exact advances, draw glyph outlines centered
    let size: f64 = font
        .split("px")
        .next()
        .and_then(|p| p.rsplit(|c: char| !c.is_ascii_digit() && c != '.').next())
        .and_then(|n| n.parse().ok())
        .unwrap_or(20.0);
    let fam = if font.contains("Allura") || font.contains("Monotype") {
        FONT_SCRIPT
    } else if font.contains("Comic") {
        FONT_COMIC
    } else if font.contains("Arial") {
        FONT_ARIAL
    } else {
        ""
    };
    if !fam.is_empty() {
        if let Some(w) = mvec_width(fam, size, text) {
            draw_mvec_word(ctx, fam, size, font, text, cx - w / 2.0, y_baseline, color);
            return;
        }
    }
    ctx.set_font(font);
    ctx.set_text_align("center");
    ctx.set_text_baseline("alphabetic");
    ctx.set_fill_style_str(color);
    // center by ink box when available: fallback webfont bearings
    // differ from the .mvec faces (advance-centering looks off-center)
    let shift = match ctx.measure_text(text) {
        Ok(m) => {
            let abl = m.actual_bounding_box_left();
            let arr = m.actual_bounding_box_right();
            if abl.is_finite() && arr.is_finite() && (abl + arr) > 0.0 {
                (arr - abl) / 2.0
            } else {
                0.0
            }
        }
        Err(_) => 0.0,
    };
    let _ = ctx.fill_text(text, cx - shift, y_baseline);
    ctx.set_text_align("left");
}

pub fn draw_dialog_frame(ctx: &CanvasRenderingContext2d, app: &App, kind: &str) {
    let path = match kind {
        "long" => "backgrounds/longdialog.png",
        "tall" => "backgrounds/talldialog.png",
        "short" => "backgrounds/shortdialog.png",
        _ => "backgrounds/dialog.png",
    };
    // soft dim, then the ornate frame image
    ctx.set_fill_style_str("rgba(24,4,36,0.45)");
    ctx.fill_rect(0.0, 0.0, W, H);
    draw_image_rect(ctx, app, path, 0.0, 0.0, W, H);
}

pub fn upgrade_cost(_id: i64, _items: &[crate::data::UpgradeItem]) -> i64 {
    // Original (`TUpgradeDialog`, `FUN_00421440`): upgrades are a free
    // choice of 1 among up to 3 offered items (priority list, prereq owned).
    // No cost exists anywhere in the binary or the Lua upgrade tables.
    0
}

/// Returns Some(id) if an upgrade was bought this frame.
/// upgrade1.lua: longdialog bg, title (0,120), 3 row buttons
/// (185,150/256/362, 425x100 item frames), click grants (UpgradeIt+SaveUpgrade).
pub fn draw_shop(ctx: &CanvasRenderingContext2d, app: &mut App, venue: u32, in_game: bool) -> Option<i64> {
    draw_dialog_frame(ctx, app, "long");
    let title = app.t("selectupgrade");
    // upgrade1 recording: Monotype30 black at y120 (baseline ~139)
    draw_centered_text(ctx, &title, 400.0, 139.0, &format!("30px {}", FONT_SCRIPT), "#000000");
    let priority: Vec<i64> = app
        .data
        .upgrades
        .priority_career
        .get(&venue.to_string())
        .cloned()
        .unwrap_or_default();
    let owned: Vec<i64> = app.player().map(|p| p.upgrades.clone()).unwrap_or_default();
    let items = app.data.upgrades.items.clone();
    let mut bought: Option<i64> = None;
    let mut shown = 0;
    for id in &priority {
        if owned.contains(id) {
            continue;
        }
        let Some(item) = items.iter().find(|i| i.description == format!("upgrade_{}", id)) else {
            continue;
        };
        if item.prereq > 0 && !owned.contains(&item.prereq) {
            continue;
        }
        if shown >= 3 {
            break;
        }
        let y = 150.0 + shown as f64 * 106.0;
        shown += 1;
        draw_image_rect(ctx, app, &item.icon, 185.0, y, 425.0, 100.0);
        let desc = app.t(&item.description);
        rich_text(
            ctx,
            &desc,
            198.0,
            y + 34.0,
            265.0,
            FONT_COMIC,
            15.0,
            "#1a1a1a",
            false,
        );
        if app.release.map(|p| in_rect(p, 185.0, y, 425.0, 100.0)).unwrap_or(false)
            && app.down_pos.map(|p| in_rect(p, 185.0, y, 425.0, 100.0)).unwrap_or(false)
        {
            bought = Some(*id);
        }
    }
    if shown == 0 {
        draw_centered_text(
            ctx,
            &app.t("upgrade_available"),
            400.0,
            300.0,
            &format!("24px {}", FONT_SCRIPT),
            BURGUNDY,
        );
    }
    let _ = in_game;
    bought
}

pub fn buy_upgrade(app: &mut App, id: i64) -> bool {
    let items = app.data.upgrades.items.clone();
    let cost = upgrade_cost(id, &items);
    let ok = match app.player_mut() {
        Some(p) if p.balance() >= cost && !p.upgrades.contains(&id) => {
            p.spent += cost;
            p.upgrades.push(id);
            true
        }
        _ => false,
    };
    if ok {
        if let Screen::Game(g) = &mut app.screen {
            if g.arcade {
                g.arcade_upgrades_taken += 1;
            }
        }
        app.sfx("audio/sfx/wedding_planning_bonus.ogg");
        app.store_save();
    } else {
        app.sfx("audio/sfx/planning_lose.ogg");
    }
    ok
}

pub fn draw_options(ctx: &CanvasRenderingContext2d, app: &mut App) -> bool {
    // options.lua layout: sfx slider (290,170) label (220,175); music
    // slider (290,240) label (220,245); fullscreen checkbox (250,310)
    // label (300,320); mutebox (425,310) label (475,320);
    // back (260,370), credits (425,370). Returns true when closing.
    draw_dialog_frame(ctx, app, "dialog");
    let mut close = false;
    // sliders: sfx (290,170), music (290,240); rail 260 wide, knob 26
    for (i, (key, y)) in [
        ("ui.dialog.options.sfxlevel.label", 170.0),
        ("ui.dialog.options.musiclevel.label", 240.0),
    ]
    .into_iter()
    .enumerate()
    {
        draw_text_left(ctx, FONT_COMIC, 19.0, "#1a1a1a", 220.0, y + 22.0, &app.t(key));
        draw_image_rect(ctx, app, "buttons/sliderrail.png", 290.0, y, 260.0, 60.0);
        let val = if i == 0 { app.save.sfx_volume } else { app.save.music_volume };
        let kx = 290.0 + val * (260.0 - 26.0);
        draw_image_rect(ctx, app, "buttons/sliderknob.png", kx, y, 26.0, 60.0);
        if app.mouse_down && in_rect(app.hover, 288.0, y, 264.0, 60.0) {
            let v = ((app.hover.0 - 290.0) / (260.0 - 26.0)).clamp(0.0, 1.0);
            if i == 0 {
                app.save.sfx_volume = v;
                app.audio.sfx_volume = v;
            } else {
                app.save.music_volume = v;
                app.audio.music_volume = v;
            }
            app.audio.sync_gains();
            app.store_save();
        }
    }
    // checkboxes: fullscreen (250,310), mute (425,310), 43x43
    for (i, (key, x)) in [
        ("ui.dialog.options.fullscreen.label", 250.0),
        ("ui.dialog.options.mutesound.label", 425.0),
    ]
    .into_iter()
    .enumerate()
    {
        let on = if i == 0 { is_fullscreen(app) } else { app.save.muted };
        let img = if on { "buttons/checkdown.png" } else { "buttons/checkup.png" };
        draw_image_rect(ctx, app, img, x, 310.0, 43.0, 43.0);
        draw_text_left(ctx, FONT_COMIC, 19.0, "#1a1a1a", x + 50.0, 332.0, &app.t(key));
        if in_rect(app.hover, x, 310.0, 175.0, 43.0) {
            if app.release.is_some() {
                if i == 0 {
                    toggle_fullscreen(app);
                } else {
                    app.save.muted = !app.save.muted;
                    app.audio.muted = app.save.muted;
                    app.audio.sync_gains();
                    app.store_save();
                }
                app.sfx("audio/sfx/main_click.ogg");
            }
        }
    }
    if script_button(ctx, app, (260.0, 370.0, 130.0, 44.0), &app.t("common.ok.label"), BtnKind::GoldLong) {
        close = true;
    }
    if script_button(ctx, app, (425.0, 370.0, 130.0, 44.0), &app.t("credits"), BtnKind::GoldLong) {
        app.options_open = false;
        app.screen = Screen::Credits { scroll: 0.0 };
    }
    // language toggle (port addition: original picks strings by locale)
    let other = match app.i18n.lang {
        crate::state::Lang::En => "Français",
        crate::state::Lang::Fr => "English",
    };
    if script_button(ctx, app, (335.0, 430.0, 130.0, 44.0), other, BtnKind::GoldLong) {
        let next = match app.i18n.lang {
            crate::state::Lang::En => crate::state::Lang::Fr,
            crate::state::Lang::Fr => crate::state::Lang::En,
        };
        app.apply_lang(next);
    }
    // Sauvegarder / Restaurer l'état (save transfer between devices)
    if script_button(ctx, app, (200.0, 490.0, 190.0, 44.0), &app.t("savestate"), BtnKind::GoldLong) {
        let code = app.export_save_code();
        let _ = app.window.prompt_with_message_and_default(&app.t("savestate_code"), &code);
    }
    if script_button(ctx, app, (410.0, 490.0, 190.0, 44.0), &app.t("restorestate"), BtnKind::GoldLong) {
        if let Ok(Some(code)) = app.window.prompt_with_message_and_default(&app.t("restorestate_prompt"), "") {
            if app.import_save_code(&code) {
                let loc = app.window.location();
                let _ = loc.set_search("");
                let _ = loc.reload();
            }
        }
    }
    close
}

fn is_fullscreen(app: &App) -> bool {
    app.window
        .document()
        .map(|d| d.fullscreen_element().is_some())
        .unwrap_or(false)
}

fn toggle_fullscreen(app: &App) {
    if let Some(doc) = app.window.document() {
        if doc.fullscreen_element().is_some() {
            let _ = doc.exit_fullscreen();
        } else if let Some(el) = doc.document_element() {
            let _ = el.request_fullscreen();
        }
    }
}

/// 4-page help book. Returns Some(true) for back-arrow handled by caller via `page` mut.
pub fn draw_help(ctx: &CanvasRenderingContext2d, app: &mut App, page: &mut usize) -> bool {
    // helpmenu1-4.lua layouts: helppage bg, title (0,8) w100000,
    // prev (330,497) / next (470,497) arrows 84x66, paginate (400,457),
    // close (650,501) 100x44. Returns true when Close clicked.
    draw_image_rect(ctx, app, "backgrounds/helppage.jpg", 0.0, 0.0, W, H);
    let pg = *page;
    // helpmenu1 recording: title Monotype36 black at y8; headers
    // Monotype20 black; body Arial14 black. Plaque in helppage.jpg
    // spans y0..59 (center ~29.5): baseline 38 centers the ink in it.
    draw_centered_text(ctx, &app.t("ui.dialog.help.title"), 400.0, 38.0, &format!("36px {}", FONT_SCRIPT), "#000000");
    let txt = |ctx: &CanvasRenderingContext2d, app: &App, key: &str, x: f64, y: f64, w: f64| {
        if key.contains("header") {
            rich_text(ctx, &app.t(key), x, y + 12.0, w, FONT_SCRIPT, 20.0, "#000000", false);
        } else {
            rich_text(ctx, &app.t(key), x, y + 9.0, w, FONT_ARIAL, 14.0, "#000000", false);
        }
    };
    let bmp = |ctx: &CanvasRenderingContext2d, app: &App, path: &str, x: f64, y: f64| {
        draw_image(ctx, app, path, x, y);
    };
    match pg {
        0 => {
            bmp(ctx, app, "images/helpscreen/headerbg.png", 105.0, 95.0);
            txt(ctx, app, "help_header_goal", 115.0, 99.0, 400.0);
            bmp(ctx, app, "images/helpscreen/help_1_image01.png", 105.0, 175.0);
            txt(ctx, app, "help_goal_text_1", 105.0, 135.0, 150.0);
            bmp(ctx, app, "images/helpscreen/help_1_image02.png", 325.0, 180.0);
            txt(ctx, app, "help_goal_text_2", 325.0, 135.0, 150.0);
            txt(ctx, app, "help_goal_text_4", 350.0, 190.0, 150.0);
            txt(ctx, app, "help_goal_text_5", 365.0, 230.0, 150.0);
            txt(ctx, app, "help_goal_text_6", 355.0, 256.0, 150.0);
            bmp(ctx, app, "images/helpscreen/help_1_image03.png", 525.0, 195.0);
            txt(ctx, app, "help_goal_text_3", 525.0, 135.0, 150.0);
            bmp(ctx, app, "images/helpscreen/headerbg.png", 105.0, 315.0);
            txt(ctx, app, "help_header_seating", 115.0, 319.0, 400.0);
            bmp(ctx, app, "images/helpscreen/help_1_image04.png", 365.0, 335.0);
            txt(ctx, app, "help_seating_text_1", 105.0, 360.0, 200.0);
            txt(ctx, app, "help_seating_text_2", 105.0, 400.0, 200.0);
        }
        1 => {
            bmp(ctx, app, "images/helpscreen/headerbg.png", 110.0, 95.0);
            txt(ctx, app, "help_header_serving", 120.0, 99.0, 400.0);
            bmp(ctx, app, "images/helpscreen/help_2_image01.png", 110.0, 205.0);
            txt(ctx, app, "help_serving_text_1", 110.0, 140.0, 175.0);
            bmp(ctx, app, "images/helpscreen/help_2_image02.png", 330.0, 220.0);
            txt(ctx, app, "help_serving_text_2", 315.0, 140.0, 170.0);
            bmp(ctx, app, "images/helpscreen/help_2_image03.png", 635.0, 160.0);
            txt(ctx, app, "help_serving_text_3", 505.0, 140.0, 130.0);
            txt(ctx, app, "help_serving_text_4", 505.0, 285.0, 120.0);
            // recording: Arial17 black, box (0,450) w100000 flags10;
            // rich tags (<b>) must not render literally
            let cap = app
                .t("help_serving_text_5")
                .replace("<b>", "")
                .replace("</b>", "")
                .replace("<i>", "")
                .replace("</i>", "");
            draw_centered_text(ctx, &cap, 400.0, 461.0, &format!("17px {}", FONT_ARIAL), "#000000");
        }
        2 => {
            bmp(ctx, app, "images/helpscreen/headerbg.png", 125.0, 90.0);
            txt(ctx, app, "help_header_disasters", 135.0, 94.0, 400.0);
            txt(ctx, app, "help_disaster_description", 135.0, 124.0, 500.0);
            let right_texts = [
                "help_disaster_bridezilla",
                "help_disaster_speakerwire",
                "help_disaster_cheftablefire",
                "help_disaster_bees",
                "help_disaster_drunkuncle",
            ];
            let right_imgs = ["bridezilla", "speakerwire", "smoke", "bees", "uncledrunk"];
            let left_imgs = ["dog", "bridesmaids", "cake", "auntcry", "uncledrunk"];
            let left_texts = [
                "help_disaster_dog",
                "help_disaster_bridesmaids",
                "help_disaster_tippingcake",
                "help_disaster_auntcrying",
                "help_disaster_drunkuncle",
            ];
            for i in 0..5 {
                let y = 165.0 + i as f64 * 65.0;
                bmp(ctx, app, &format!("images/helpscreen/{}.png", left_imgs[i]), 125.0, y);
                txt(ctx, app, left_texts[i], 195.0, y, 150.0);
                if i < 4 {
                    bmp(ctx, app, &format!("images/helpscreen/{}.png", right_imgs[i]), 425.0, y);
                    txt(ctx, app, right_texts[i], 495.0, y, 150.0);
                }
            }
        }
        _ => {
            bmp(ctx, app, "images/helpscreen/headerbg.png", 100.0, 90.0);
            txt(ctx, app, "help_header_guests", 110.0, 94.0, 400.0);
            txt(ctx, app, "help_guests_description", 110.0, 124.0, 300.0);
            let guests: [(&str, &str); 12] = [
                ("allison", "help_guest_allison"), ("al", "help_guest_al"),
                ("derek", "help_guest_derek"), ("aunt", "help_guest_auntethel"),
                ("diane", "help_guest_diane"), ("uncle", "help_guest_uncleernie"),
                ("bob", "help_guest_bob"), ("chuck", "help_guest_chuck"),
                ("chloe", "help_guest_chloe"), ("betty", "help_guest_betty"),
                ("allison", "help_guest_allison"), ("allison", "help_guest_allison"),
            ];
            for (i, (img, key)) in guests.iter().take(10).enumerate() {
                let x = 100.0 + (i % 4) as f64 * 160.0;
                let y = 155.0 + (i / 4) as f64 * 115.0;
                bmp(ctx, app, &format!("images/helpscreen/{img}.png"), x, y);
                txt(ctx, app, key, x + 55.0, y, 80.0);
            }
        }
    }
    // paginate recording: box (400,457) w100000 h100000 flags18
    // (center+middle) -> clamped to the window (400..800, 457..600),
    // center (600, 528.5): the text sits right beside the next arrow
    // (470,497) 84x66, not between the arrows
    draw_centered_text(ctx, &app.t(&format!("help_paginate_{}", pg + 1)), 600.0, 533.0, &format!("20px {}", FONT_SCRIPT), "#000000");
    let arrow = |ctx: &CanvasRenderingContext2d, app: &App, x: f64, kind: &str| -> bool {
        let (up, down, over) = if kind == "l" {
            ("buttons/arrowleft_up.png", "buttons/arrowleft_down.png", "buttons/arrowleft_over.png")
        } else {
            ("buttons/arrowright_up.png", "buttons/arrowright_down.png", "buttons/arrowright_over.png")
        };
        let hover = in_rect(app.hover, x, 497.0, 84.0, 66.0);
        let pressed = hover && app.mouse_down && app.down_pos.map(|p| in_rect(p, x, 497.0, 84.0, 66.0)).unwrap_or(false);
        draw_image_rect(ctx, app, if pressed { down } else if hover { over } else { up }, x, 497.0, 84.0, 66.0);
        hover && app.release.map(|p| in_rect(p, x, 497.0, 84.0, 66.0)).unwrap_or(false)
            && app.down_pos.map(|p| in_rect(p, x, 497.0, 84.0, 66.0)).unwrap_or(false)
    };
    if pg > 0 && arrow(ctx, app, 330.0, "l") {
        *page -= 1;
    }
    if pg < 3 && arrow(ctx, app, 470.0, "r") {
        *page += 1;
    }
    script_button(ctx, app, (650.0, 501.0, 100.0, 44.0), &app.t("close"), BtnKind::GoldLong)
}

pub fn draw_highscores(ctx: &CanvasRenderingContext2d, app: &mut App, tab_global: &mut bool) {
    draw_dialog_frame(ctx, app, "dialog");
    draw_centered_text(
        ctx,
        &app.t("highscoreheader"),
        400.0,
        180.0,
        &format!("36px {}", FONT_SCRIPT),
        BURGUNDY,
    );
    let local_sel = !*tab_global;
    if script_button(
        ctx, app,
        (190.0, 200.0, 190.0, 40.0),
        &app.t("localhighscores"),
        BtnKind::GoldLong,
    ) && !local_sel {
        *tab_global = false;
    }
    if script_button(
        ctx, app,
        (420.0, 200.0, 190.0, 40.0),
        &app.t("globalhighscores"),
        BtnKind::GoldLong,
    ) && local_sel {
        *tab_global = true;
    }
    if local_sel {
        let mut scores = app.save.arcade_scores.clone();
        scores.sort_by(|a, b| b.1.cmp(&a.1));
        let mut y = 285.0;
        if scores.is_empty() {
            draw_centered_text(
                ctx,
                &app.t("ui.dialog.highscores.local.label"),
                400.0,
                y,
                &format!("700 18px {}", FONT_COMIC),
                "#1a1a1a",
            );
        }
        for (i, (name, score, venue)) in scores.iter().take(8).enumerate() {
            let line = format!("{}. {} — ${} ({})", i + 1, name, score, crate::screens::venue_name(app, *venue));
            draw_centered_text(
                ctx,
                &line,
                400.0,
                y,
                &format!("700 18px {}", FONT_COMIC),
                "#1a1a1a",
            );
            y += 26.0;
        }
    } else {
        rich_text(
            ctx,
            &app.t("globalhighscoreinfo"),
            180.0,
            280.0,
            440.0,
            FONT_COMIC,
            17.0,
            "#1a1a1a",
            true,
        );
        draw_centered_text(
            ctx,
            &app.t("ui.dialog.highscores.global.connecting.label"),
            400.0,
            360.0,
            &format!("700 17px {}", FONT_COMIC),
            BURGUNDY,
        );
        draw_centered_text(
            ctx,
            &app.t("ui.dialog.highscores.global.server_error.message"),
            400.0,
            388.0,
            &format!("16px {}", FONT_COMIC),
            "#1a1a1a",
        );
    }
}

pub fn lang_is_fr(app: &App) -> bool {
    app.i18n.lang == Lang::Fr
}
