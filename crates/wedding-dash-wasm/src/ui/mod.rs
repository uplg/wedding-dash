//! Canvas drawing helpers + shared screens (options, shop, help, scores).

use crate::state::{App, H, Screen, W};
use web_sys::CanvasRenderingContext2d;

mod dialogs;
mod text;
pub use dialogs::*;
pub use text::*;

pub const FONT_SCRIPT: &str = "'Allura','Monotype Corsiva',cursive";
pub const FONT_COMIC: &str = "'Comic Neue','Comic Sans MS',cursive";
pub const FONT_ARIAL: &str = "Arial,Helvetica,sans-serif";

thread_local! {
    static FONT_METRICS: std::cell::RefCell<std::collections::HashMap<String, crate::assets::FontMetrics>> =
        std::cell::RefCell::new(std::collections::HashMap::new());
}

thread_local! {
    /// Text-overflow reports, collected only while enabled (bot API
    /// `wd_overflows`, cheatmode): one line per distinct problem.
    static OVERFLOWS: std::cell::RefCell<Option<std::collections::BTreeSet<String>>> =
        const { std::cell::RefCell::new(None) };
}

/// Start (true) or stop collecting text-overflow reports.
pub fn overflow_check(on: bool) {
    OVERFLOWS.with(|o| *o.borrow_mut() = if on { Some(Default::default()) } else { None });
}

/// Record a text that does not fit the area it is drawn in.
pub fn report_overflow(kind: &str, text: &str, detail: String) {
    OVERFLOWS.with(|o| {
        if let Some(set) = o.borrow_mut().as_mut() {
            let t: String = text.chars().take(60).collect();
            set.insert(format!("{kind}: \"{}\" {detail}", t.replace('\n', " ")));
        }
    });
}

/// Rectangles of the texts drawn this frame (only while collecting).
type TextRect = (f64, f64, f64, f64, String);
thread_local! {
    static TEXT_RECTS: std::cell::RefCell<Vec<TextRect>> = const { std::cell::RefCell::new(Vec::new()) };
}

fn collecting() -> bool {
    OVERFLOWS.with(|o| o.borrow().is_some())
}

/// Note a drawn line of text: left x, baseline, width, size, family.
pub fn record_text(x: f64, baseline: f64, w: f64, size: f64, fam: &str, text: &str) {
    if !collecting() || text.trim().is_empty() || w <= 0.0 {
        return;
    }
    let asc = text::ascent_px(fam, size, size * 0.8);
    let top = baseline - asc;
    let bottom = top + size * 0.8;
    TEXT_RECTS.with(|r| r.borrow_mut().push((x, top, x + w, bottom, text.to_string())));
}

/// Drop the texts recorded so far this frame (covered by a modal dialog).
pub fn forget_frame_texts() {
    TEXT_RECTS.with(|r| r.borrow_mut().clear());
}

/// End of frame: report texts leaving the 800x600 screen, and (when
/// `overlaps`) texts drawn over each other.
pub fn check_frame_texts(overlaps: bool) {
    let rects = TEXT_RECTS.with(|r| std::mem::take(&mut *r.borrow_mut()));
    if !collecting() {
        return;
    }
    for (x1, y1, x2, y2, t) in &rects {
        if *x1 < -1.0 || *x2 > W + 1.0 || *y1 < -1.0 || *y2 > H + 1.0 {
            report_overflow("offscreen", t, format!("[{x1:.0},{y1:.0} - {x2:.0},{y2:.0}]"));
        }
    }
    if !overlaps {
        return;
    }
    for (i, a) in rects.iter().enumerate() {
        for b in &rects[i + 1..] {
            let ix = a.2.min(b.2) - a.0.max(b.0);
            let iy = a.3.min(b.3) - a.1.max(b.1);
            // ignore touching line boxes: real overlaps cover a good part
            // of the smaller text's height
            let small_h = (a.3 - a.1).min(b.3 - b.1);
            if ix > 2.0 && iy > small_h * 0.3 && a.4 != b.4 {
                report_overflow(
                    "overlap",
                    &a.4,
                    format!("with \"{}\" at ({:.0},{:.0})", b.4.chars().take(40).collect::<String>(), a.0, a.1),
                );
            }
        }
    }
}

/// Reports collected since the last call.
pub fn take_overflows() -> Vec<String> {
    OVERFLOWS.with(|o| o.borrow_mut().as_mut().map(|s| std::mem::take(s).into_iter().collect()).unwrap_or_default())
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
            if let Some((base, _, _, _)) = decompose_accent(cp)
                && (!fm.placeholder.contains(&cp) || !fm.adv.contains_key(&cp))
                && fm.adv.contains_key(&base)
                && !fm.placeholder.contains(&base)
            {
                total += fm.adv[&base] as f64 * fm.glyph_scale(size);
                continue;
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

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum BtnKind {
    GoldLong,
    PurpleLong,
}

impl BtnKind {
    fn images(&self, state: BtnState) -> [&'static str; 3] {
        match (self, state) {
            (BtnKind::GoldLong, BtnState::Normal) => {
                ["buttons/buttonup.png", "buttons/buttondown.png", "buttons/buttonrollover.png"]
            }
            (BtnKind::GoldLong, BtnState::Pressed) => {
                ["buttons/buttondown.png", "buttons/buttondown.png", "buttons/buttonrollover.png"]
            }
            (BtnKind::GoldLong, BtnState::Hover) => {
                ["buttons/buttonrollover.png", "buttons/buttondown.png", "buttons/buttonrollover.png"]
            }
            (BtnKind::PurpleLong, BtnState::Normal) => [
                "buttons/highscores_btn_purp_idle.png",
                "buttons/highscores_btn_purp_down.png",
                "buttons/highscores_btn_purp_hl.png",
            ],
            (BtnKind::PurpleLong, BtnState::Pressed) => [
                "buttons/highscores_btn_purp_down.png",
                "buttons/highscores_btn_purp_down.png",
                "buttons/highscores_btn_purp_hl.png",
            ],
            (BtnKind::PurpleLong, BtnState::Hover) => [
                "buttons/highscores_btn_purp_hl.png",
                "buttons/highscores_btn_purp_down.png",
                "buttons/highscores_btn_purp_hl.png",
            ],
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

pub fn draw_image_rect(ctx: &CanvasRenderingContext2d, app: &App, path: &str, x: f64, y: f64, w: f64, h: f64) {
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
    // Some frame rects exceed the actual sheet bounds (e.g. headicon
    // frames are a few px larger than their PNGs). Chrome clips the
    // source rect, but Safari draws NOTHING for an out-of-bounds
    // source — clamp the rect to the real image, scaling the dest
    // (and the reg anchor) by the same factor.
    let (mut sw, mut sh) = (fr.w as f64, fr.h as f64);
    let mut clamp_s = 1.0f64;
    if let Some(img) = app.assets.image(&sheet) {
        let iw = img.width() as f64;
        let ih = img.height() as f64;
        let avail_w = (iw - fr.x as f64).max(0.0);
        let avail_h = (ih - fr.y as f64).max(0.0);
        if fr.w > 0 && fr.h > 0 {
            clamp_s = (avail_w / fr.w as f64).min(avail_h / fr.h as f64).clamp(0.0, 1.0);
            sw *= clamp_s;
            sh *= clamp_s;
        }
    }
    if flip {
        ctx.save();
        ctx.translate(x, y).ok()?;
        ctx.scale(-1.0, 1.0).ok()?;
        draw_image_src(
            ctx,
            app,
            &sheet,
            fr.x as f64,
            fr.y as f64,
            sw,
            sh,
            -(fr.w - fr.regx) as f64 * clamp_s,
            -(fr.regy) as f64 * clamp_s,
            sw,
            sh,
        );
        ctx.restore();
        Some((fr.w as f64, fr.h as f64))
    } else {
        draw_image_src(
            ctx,
            app,
            &sheet,
            fr.x as f64,
            fr.y as f64,
            sw,
            sh,
            x - fr.regx as f64 * clamp_s,
            y - fr.regy as f64 * clamp_s,
            sw,
            sh,
        );
        Some((fr.w as f64, fr.h as f64))
    }
}

pub fn anim_frame_size(app: &App, anim_path: &str) -> (f64, f64, f64, f64) {
    // (w, h, regx, regy) of first frame
    if let Some(a) = app.assets.anim(anim_path)
        && let Some(f) = a.frames.first()
    {
        return (f.w as f64, f.h as f64, f.regx as f64, f.regy as f64);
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
        // source caps are a fixed quarter of the image; on narrow buttons
        // the destination caps shrink and the corners are scaled down
        // (previously the source slice shrank too, cropping the corners)
        let src_cap = iw * 0.25;
        let cap = src_cap.min(w * 0.4);
        let _ = ctx.draw_image_with_image_bitmap_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
            &img, 0.0, 0.0, src_cap, ih, x, y, cap, h,
        );
        let _ = ctx.draw_image_with_image_bitmap_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
            &img,
            src_cap,
            0.0,
            iw - 2.0 * src_cap,
            ih,
            x + cap,
            y,
            (w - 2.0 * cap).max(1.0),
            h,
        );
        let _ = ctx.draw_image_with_image_bitmap_and_sw_and_sh_and_dx_and_dy_and_dw_and_dh(
            &img,
            iw - src_cap,
            0.0,
            src_cap,
            ih,
            x + w - cap,
            y,
            cap,
            h,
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
        BtnKind::PurpleLong => 24.0 * 0.0,
        _ => 0.0,
    };
    let tw = mvec_width(FONT_SCRIPT, 24.0, label).unwrap_or(0.0);
    if tw > 0.0 {
        draw_mvec_word(
            ctx,
            FONT_SCRIPT,
            24.0,
            &format!("24px {}", FONT_SCRIPT),
            label,
            x + (w - tw) / 2.0,
            y + h / 2.0 + 24.0 * 0.35 + vbonus,
            "#6a5a52",
        );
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
    let (mut x, y, mut w, h) = rect;
    // a label longer than the art (translations): widen the button around
    // its centre, up to 130 %, before shrinking the font
    let natural = mvec_width(font_family, font_size, label).unwrap_or_else(|| {
        ctx.set_font(&format!("{}px {}", font_size, font_family));
        text_w(ctx, label)
    });
    if natural > w - 14.0 {
        let grown = (natural + 18.0).min(w * 1.3);
        x -= (grown - w) / 2.0;
        w = grown;
    }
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
    if fs < font_size * 0.65 {
        report_overflow(
            "button",
            label,
            format!("{:.0}% of {font_size}px in {w:.0}px at ({x:.0},{y:.0})", fs / font_size * 100.0),
        );
    }
    let dy = if pressed { 1.0 } else { 0.0 };
    // purple art buttons: original captures (main menu + hiscore view)
    // put the label ink essentially at pill center with the generic
    // baseline (delta 0..+3px) — no special offset
    let vbonus = match kind {
        BtnKind::PurpleLong => fs * 0.0,
        _ => 0.0,
    };
    let tw2 = mvec_width(font_family, fs, label).unwrap_or(tw * fs / font_size);
    let font_css = format!("{}px {}", fs, font_family);
    if !draw_mvec_word(
        ctx,
        font_family,
        fs,
        &font_css,
        label,
        x + (w - tw2) / 2.0,
        y + h / 2.0 + dy + fs * 0.35 + vbonus,
        text_color,
    ) {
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
