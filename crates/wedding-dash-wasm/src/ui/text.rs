//! Text rendering: rich text markup, wrapping, and exact glyph layout from the original .mvec font metrics.

use super::*;

/// Largest font size <= `size` (down to 60 % of it) whose wrapped text
/// fits `box_h`. Used where translated text is longer than the original
/// layout planned for (French comic bubbles).
pub fn fit_font_size(
    ctx: &CanvasRenderingContext2d,
    text: &str,
    max_w: f64,
    box_h: f64,
    font_family: &str,
    size: f64,
) -> f64 {
    let mut s = size;
    while s > size * 0.6 {
        let (lines, line_h) = wrap_rich_text(ctx, text, max_w, font_family, s);
        let widest = lines.iter().map(|l| line_width(ctx, l)).fold(0.0, f64::max);
        if lines.len() as f64 * line_h <= box_h + line_h * 0.15 && widest <= max_w + 1.0 {
            break;
        }
        s -= 0.5;
    }
    s
}

/// Drawn width of a wrapped line (same measure as rich_text_box).
fn line_width(ctx: &CanvasRenderingContext2d, line: &[RichWord]) -> f64 {
    let mut total = 0.0;
    for w in line {
        ctx.set_font(&w.font);
        if w.space_before && total > 0.0 {
            total += rich_space_measure(ctx, w);
        }
        total += rich_word_measure(ctx, w);
    }
    total
}

/// Height of the ascent above the baseline for a line of `line_h`, from
/// the face's .mvec metrics (ascent / (ascent + descent)), else 3/4.
pub(super) fn ascent_px(font_family: &str, _size: f64, line_h: f64) -> f64 {
    let key = if font_family == FONT_SCRIPT {
        "monotype_corsiva"
    } else if font_family == FONT_COMIC {
        "comic_book"
    } else if font_family == FONT_ARIAL {
        "arial"
    } else {
        ""
    };
    let frac = FONT_METRICS
        .with(|cell| {
            cell.borrow().get(key).and_then(|fm| {
                let (a, d) = (fm.ascent_units.abs() as f64, fm.descent_units.abs() as f64);
                (a + d > 0.0).then_some(a / (a + d))
            })
        })
        .unwrap_or(0.75);
    line_h * frac
}

#[derive(Clone, Default)]
pub(super) struct Seg {
    text: String,
    bold: bool,
    italic: bool,
    size: Option<f64>,
    br: bool,
    center: bool,
}
pub(super) fn parse_rich(text: &str) -> Vec<Seg> {
    let mut segs: Vec<Seg> = Vec::new();
    let mut bold = false;
    let mut italic = false;
    let mut size: Option<f64> = None;
    let mut center = false;
    let mut cur = String::new();
    let mut chars = text.chars().peekable();
    let push = |segs: &mut Vec<Seg>, cur: &mut String, bold: bool, italic: bool, size: Option<f64>, center: bool| {
        if !cur.is_empty() {
            segs.push(Seg { text: std::mem::take(cur), bold, italic, size, br: false, center });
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
pub(super) struct RichWord {
    text: String,
    font: String,
    fam: String,
    size: f64,
    space_before: bool,
    center: bool,
}
pub(super) fn rich_word_measure(ctx: &CanvasRenderingContext2d, w: &RichWord) -> f64 {
    if let Some(mw) = mvec_width(&w.fam, w.size, &w.text) {
        return mw;
    }
    ctx.set_font(&w.font);
    text_w(ctx, &w.text)
}
pub(super) fn rich_space_measure(ctx: &CanvasRenderingContext2d, w: &RichWord) -> f64 {
    if let Some(mw) = mvec_width(&w.fam, w.size, " ") {
        return mw;
    }
    ctx.set_font(&w.font);
    text_w(ctx, " ")
}
/// Tokenize + wrap rich text into lines (shared by rich_text_box and the
/// bubble-sizing measurement). Returns (lines, line_height).
pub(super) fn wrap_rich_text(
    ctx: &CanvasRenderingContext2d,
    text: &str,
    max_w: f64,
    font_family: &str,
    font_size: f64,
) -> (Vec<Vec<RichWord>>, f64) {
    let segs = parse_rich(text);
    let mut words: Vec<RichWord> = Vec::new();
    words.push(RichWord {
        text: String::new(),
        font: String::new(),
        fam: String::new(),
        size: font_size,
        space_before: false,
        center: false,
    });
    let mut pending_space = false;
    for seg in &segs {
        if seg.br {
            words.push(RichWord {
                text: "\n".into(),
                font: String::new(),
                fam: String::new(),
                size: font_size,
                space_before: false,
                center: seg.center,
            });
            pending_space = false;
            continue;
        }
        let sz = seg.size.unwrap_or(font_size);
        let weight = if seg.bold { "700 " } else { "" };
        let style = if seg.italic { "italic " } else { "" };
        let font = format!("{}{}{}px {}", style, weight, sz, font_family);
        for (i, part) in seg.text.split_whitespace().enumerate() {
            if i > 0 || pending_space {
                words.push(RichWord {
                    text: part.to_string(),
                    font: font.clone(),
                    fam: font_family.to_string(),
                    size: sz,
                    space_before: true,
                    center: seg.center,
                });
            } else if words.last().map(|w| w.text.is_empty()).unwrap_or(false) && words.len() == 1 {
                words.push(RichWord {
                    text: part.to_string(),
                    font: font.clone(),
                    fam: font_family.to_string(),
                    size: sz,
                    space_before: false,
                    center: seg.center,
                });
            } else {
                words.push(RichWord {
                    text: part.to_string(),
                    font: font.clone(),
                    fam: font_family.to_string(),
                    size: sz,
                    space_before: true,
                    center: seg.center,
                });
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
        let em =
            if key.is_empty() { None } else { FONT_METRICS.with(|cell| cell.borrow().get(key).map(|fm| fm.line_em)) };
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
        let sp = if w.space_before && !lines.last().unwrap().is_empty() { rich_space_measure(ctx, w) } else { 0.0 };
        if line_w + sp + tw > max_w && !lines.last().unwrap().is_empty() {
            lines.push(Vec::new());
            line_w = 0.0;
        }
        let sp2 = if w.space_before && !lines.last().unwrap().is_empty() { rich_space_measure(ctx, w) } else { 0.0 };
        line_w += sp2 + tw;
        lines.last_mut().unwrap().push(w.clone());
    }
    (lines, line_h)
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
    // `y` is the first baseline, except when centring vertically: then the
    // glyph block (ascent of the first line .. descent of the last) is
    // centred in the box, so the first baseline sits one ascent below the
    // block top (it used to sit on it, pushing text up out of bubbles)
    let mut yy = if valign_center && box_h > 0.0 {
        y + (box_h - total_h) / 2.0 + ascent_px(font_family, font_size, line_h)
    } else {
        y
    };
    if box_h > 0.0 && total_h > box_h + 2.0 {
        report_overflow(
            "box",
            text,
            format!("{} lines = {total_h:.0}px in {box_h:.0}px at ({x:.0},{y:.0})", lines.len()),
        );
    }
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
        if total > max_w + 2.0 && max_w > 0.0 {
            let words: String = line.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
            report_overflow("line", &words, format!("{total:.0}px in {max_w:.0}px at ({x:.0},{y:.0})"));
        }
        let line_center = align_center || line.first().map(|w| w.center).unwrap_or(false);
        let mut xx = if line_center { x + ((max_w - total) / 2.0).max(0.0) } else { x };
        if let Some(first) = line.first() {
            let words: String = line.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
            record_text(xx, yy, total, first.size, font_family, &words);
        }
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
pub(super) fn decompose_accent(cp: u32) -> Option<(u32, u32, bool, f64)> {
    // (grave, acute, circumflex, tilde, diaeresis) accent codepoints
    const G: u32 = 0x60;
    const A: u32 = 0x27;
    const C: u32 = 0x5e;
    const T: u32 = 0x7e;
    const D: u32 = 0x22;
    let (base, acc, below, xs) = match cp {
        0xC0 => (0x41, G, false, 1.0),
        0xC1 => (0x41, A, false, 1.0),
        0xC2 => (0x41, C, false, 0.55),
        0xC3 => (0x41, T, false, 1.0),
        0xC4 => (0x41, D, false, 1.0),
        0xC8 => (0x45, G, false, 1.0),
        0xC9 => (0x45, A, false, 1.0),
        0xCA => (0x45, C, false, 0.55),
        0xCB => (0x45, D, false, 1.0),
        0xCC => (0x49, G, false, 1.0),
        0xCD => (0x49, A, false, 1.0),
        0xCE => (0x49, C, false, 0.55),
        0xCF => (0x49, D, false, 1.0),
        0xD2 => (0x4f, G, false, 1.0),
        0xD3 => (0x4f, A, false, 1.0),
        0xD4 => (0x4f, C, false, 0.55),
        0xD5 => (0x4f, T, false, 1.0),
        0xD6 => (0x4f, D, false, 1.0),
        0xD9 => (0x55, G, false, 1.0),
        0xDA => (0x55, A, false, 1.0),
        0xDB => (0x55, C, false, 0.55),
        0xDC => (0x55, D, false, 1.0),
        0xDD => (0x59, A, false, 1.0),
        0xD1 => (0x4e, T, false, 1.0),
        0xC7 => (0x43, 0x2c, true, 1.0),
        0xE0 => (0x61, G, false, 1.0),
        0xE1 => (0x61, A, false, 1.0),
        0xE2 => (0x61, C, false, 0.55),
        0xE3 => (0x61, T, false, 1.0),
        0xE4 => (0x61, D, false, 1.0),
        0xE8 => (0x65, G, false, 1.0),
        0xE9 => (0x65, A, false, 1.0),
        0xEA => (0x65, C, false, 0.55),
        0xEB => (0x65, D, false, 1.0),
        0xEC => (0x69, G, false, 1.0),
        0xED => (0x69, A, false, 1.0),
        0xEE => (0x69, C, false, 0.55),
        0xEF => (0x69, D, false, 1.0),
        0xF2 => (0x6f, G, false, 1.0),
        0xF3 => (0x6f, A, false, 1.0),
        0xF4 => (0x6f, C, false, 0.55),
        0xF5 => (0x6f, T, false, 1.0),
        0xF6 => (0x6f, D, false, 1.0),
        0xF9 => (0x75, G, false, 1.0),
        0xFA => (0x75, A, false, 1.0),
        0xFB => (0x75, C, false, 0.55),
        0xFC => (0x75, D, false, 1.0),
        0xFD => (0x79, A, false, 1.0),
        0xFF => (0x79, D, false, 1.0),
        0xF1 => (0x6e, T, false, 1.0),
        0xE7 => (0x63, 0x2c, true, 1.0),
        _ => return None,
    };
    Some((base, acc, below, xs))
}
/// Design-space ink bounds (minX, maxX, minY, maxY) of a glyph.
pub(super) fn glyph_bbox(fm: &crate::assets::FontMetrics, cp: u32) -> Option<(f64, f64, f64, f64)> {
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
    if minx.is_finite() { Some((minx, maxx, miny, maxy)) } else { None }
}
/// Draw one word with .mvec glyph outlines (Path2D fill, nonzero winding),
/// advancing by the exact .mvec advances. Returns false when no metrics
/// are available for the family (caller falls back to fillText).
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_mvec_word(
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
            if lacking
                && let Some((base_cp, acc_cp, below, acc_xs)) = decompose_accent(cp)
                && fm.has_glyph(base_cp)
                && fm.has_glyph(acc_cp)
            {
                let scale = fm.glyph_scale(size);
                let base_sy = scale * fm.glyph_scale_map(base_cp);
                let acc_sy = scale * fm.glyph_scale_map(acc_cp);
                let adv = fm.adv.get(&base_cp).copied().unwrap_or(fm.space_adv) as f64 * scale;
                let draw_groups = |ctx: &CanvasRenderingContext2d,
                                   groups: &Vec<(Option<[u8; 3]>, Vec<crate::assets::OutlineSeg>)>,
                                   ox: f64,
                                   oy: f64,
                                   accent: Option<(f64, f64, f64)>| {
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
                                crate::assets::OutlineSeg::Move(px, py) => {
                                    let (sx, sy) = pt(px, py);
                                    path.move_to(sx, sy);
                                }
                                crate::assets::OutlineSeg::Line(px, py) => {
                                    let (sx, sy) = pt(px, py);
                                    path.line_to(sx, sy);
                                }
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
                    let shift_y = if below { by1 - ay0 + 400.0 } else { by0 - ay1 - 600.0 };
                    let _ = acx;
                    if let Some(groups) = fm.outlines.get(&acc_cp) {
                        draw_groups(ctx, groups, bcx, 0.0, Some((acx, shift_y, acc_xs)));
                    }
                }
                any = true;
                x += adv;
                continue;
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
    let ok = draw_mvec_word(ctx, fam, size, &font_css, text, x, y, color);
    if ok && let Some(w) = mvec_width(fam, size, text) {
        record_text(x, y, w, size, fam, text);
    }
    ok
}
/// Left-aligned text with .mvec glyphs when available, canvas fallback.
pub fn draw_text_left(ctx: &CanvasRenderingContext2d, fam: &str, size: f64, color: &str, x: f64, y: f64, text: &str) {
    if draw_text_mvec_left(ctx, fam, size, color, x, y, text) {
        return;
    }
    ctx.set_font(&format!("{}px {}", size, fam));
    ctx.set_fill_style_str(color);
    ctx.set_text_align("left");
    ctx.set_text_baseline("alphabetic");
    let _ = ctx.fill_text(text, x, y);
    record_text(x, y, text_w(ctx, text), size, fam, text);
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
    if let Some(w) = mvec_width(fam, size, text)
        && draw_text_mvec_left(ctx, fam, size, color, right_x - w, y, text)
    {
        return;
    }
    ctx.set_font(&format!("{}px {}", size, fam));
    ctx.set_fill_style_str(color);
    ctx.set_text_align("right");
    ctx.set_text_baseline("alphabetic");
    let _ = ctx.fill_text(text, right_x, y);
    ctx.set_text_align("left");
    let w = text_w(ctx, text);
    record_text(right_x - w, y, w, size, fam, text);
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
    if !fam.is_empty()
        && let Some(w) = mvec_width(fam, size, text)
    {
        draw_mvec_word(ctx, fam, size, font, text, cx - w / 2.0, y_baseline, color);
        record_text(cx - w / 2.0, y_baseline, w, size, fam, text);
        return;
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
            if abl.is_finite() && arr.is_finite() && (abl + arr) > 0.0 { (arr - abl) / 2.0 } else { 0.0 }
        }
        Err(_) => 0.0,
    };
    let _ = ctx.fill_text(text, cx - shift, y_baseline);
    ctx.set_text_align("left");
    let w = text_w(ctx, text);
    record_text(cx - w / 2.0, y_baseline, w, size, fam, text);
}
