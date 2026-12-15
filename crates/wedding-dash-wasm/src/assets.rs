//! Asset loading: logical paths (as used by the original scripts, e.g.
//! "assets/images/table/redtable" or "images/bg_backyard") resolve through
//! web/assets/index.json to real files. Windows was case-insensitive, so
//! lookup is case-insensitive too ("char/" vs "CHAR/").

use crate::data::AnimDef;
use js_sys::Promise;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{ImageBitmap, Window};

/// One glyph outline segment (design units, y-up), decoded from the
/// .mvec outline stream (FUN_004a8020 tessellation switch): op1 contour
/// start, op2/op3 delta accumulators (span-fill only, no geometry),
/// op4 move (s16 x,y), op5 line (s16 x,y), op6 quadratic (s16 cx,cy,x,y),
/// op7 color (u8 r,g,b), op8 end.
#[derive(Clone, Copy, Debug)]
pub enum OutlineSeg {
    Move(f32, f32),
    Line(f32, f32),
    Quad(f32, f32, f32, f32),
}

/// Parsed .mvec font (FUN_004b05d0): header "MVC4", u16 glyph count at
/// +4, then 18-byte records at +12: u32 codepoint, u16 advance at +12
/// (design units, 24576 = 12*2048 em), u24 outline offset at +14.
/// Outlines are stored in codepoint order after the records.
#[derive(Clone)]
pub struct FontMetrics {
    pub adv: HashMap<u32, u32>,
    pub space_adv: u32,
    /// (ascent + descent) in em: ascent = |s16(rec+8 of 'W')| (parser
    /// FUN_004b05d0 this+0x10), descent = max s16(rec+10) (this+0x14 scan).
    pub line_em: f64,
    /// codepoint -> color-grouped paths: (rgb override, segments)
    pub outlines: HashMap<u32, Vec<(Option<[u8; 3]>, Vec<OutlineSeg>)>>,
    /// codepoints whose outline is the shared .notdef placeholder (the
    /// Comic Book face ships one identical hollow-rectangle outline for
    /// every cp in 161..=255): treated as missing, like the original
    /// engine's glyph-find fallback to the default font (FUN_0047d8c0).
    pub placeholder: std::collections::HashSet<u32>,
    /// ascent (|s16 rec+8 of 'W'|) and descent (max s16 rec+10, cp<128)
    /// in design units (parser FUN_004b05d0 fields this+0x10/+0x14).
    pub ascent_units: i32,
    pub descent_units: i32,
    /// per-glyph Y normalization from FUN_004b05d0 (1.0 omitted):
    /// 1/max(|rec+8|/denA, rec+10/denB) when > 1, with
    /// denA = ascent + total·0.05/((1−0.05²)·0.3),
    /// denB = descent + total/(1−0.05²).
    pub glyph_scale: HashMap<u32, f64>,
}

impl FontMetrics {
    pub fn parse(data: &[u8]) -> Option<FontMetrics> {
        if data.len() < 12 || &data[0..4] != b"MVC4" {
            return None;
        }
        let count = u16::from_le_bytes([data[4], data[5]]) as usize;
        let mut adv = HashMap::new();
        let mut offsets: Vec<(u32, usize)> = Vec::new();
        let mut metrics: Vec<(u32, i32, i32)> = Vec::new();
        let mut ascent_units: i32 = 0;
        let mut descent_units: i32 = 0;
        for i in 0..count {
            let base = 12 + i * 18;
            if base + 18 > data.len() {
                break;
            }
            let cp = u32::from_le_bytes([data[base], data[base + 1], data[base + 2], data[base + 3]]);
            let a = u16::from_le_bytes([data[base + 12], data[base + 13]]) as u32;
            let off = data[base + 14] as usize | ((data[base + 15] as usize) << 8) | ((data[base + 16] as usize) << 16);
            let f8 = i16::from_le_bytes([data[base + 8], data[base + 9]]) as i32;
            let f10 = i16::from_le_bytes([data[base + 10], data[base + 11]]) as i32;
            if cp == 0x57 {
                ascent_units = f8.abs();
            }
            // parser descent scan (FUN_004b05d0): max s16(rec+10) over cp<128
            if cp < 128 && f10 > descent_units {
                descent_units = f10;
            }
            adv.insert(cp, a);
            offsets.push((cp, off));
            metrics.push((cp, f8, f10));
        }
        let space_adv = adv.get(&32).copied().unwrap_or(0);
        let line_em = if ascent_units > 0 { (ascent_units + descent_units) as f64 / 24576.0 } else { 1.28 };
        // outlines stored in codepoint order: end = next record's offset
        let mut outlines: HashMap<u32, Vec<(Option<[u8; 3]>, Vec<OutlineSeg>)>> = HashMap::new();
        for (idx, &(cp, start)) in offsets.iter().enumerate() {
            let end = if idx + 1 < offsets.len() { offsets[idx + 1].1 } else { data.len() };
            if start < end
                && end <= data.len()
                && let Some(o) = parse_outline(&data[start..end])
            {
                outlines.insert(cp, o);
            }
        }
        // placeholder detection: large groups of glyphs sharing one
        // identical outline stream (Comic Book cp>=161 .notdef rect)
        let mut placeholder = HashSet::new();
        {
            use std::collections::hash_map::DefaultHasher;
            use std::hash::{Hash, Hasher};
            let mut groups: HashMap<(usize, u64), Vec<u32>> = HashMap::new();
            for (idx, &(cp, start)) in offsets.iter().enumerate() {
                let end = if idx + 1 < offsets.len() { offsets[idx + 1].1 } else { data.len() };
                if start < end && end <= data.len() {
                    let mut h = DefaultHasher::new();
                    data[start..end].hash(&mut h);
                    groups.entry((end - start, h.finish())).or_default().push(cp);
                }
            }
            for cps in groups.values() {
                if cps.len() >= 8 {
                    placeholder.extend(cps.iter().copied());
                }
            }
        }
        // per-glyph Y normalization (parser tail): shrink glyphs whose
        // bbox exceeds denA/denB so their ink fits the line box
        let mut glyph_scale: HashMap<u32, f64> = HashMap::new();
        {
            let total = (ascent_units + descent_units) as f64;
            if total > 0.0 {
                let den_a = ascent_units as f64 + total * (0.05 / ((1.0 - 0.05f64.powi(2)) * 0.3));
                let den_b = descent_units as f64 + total / (1.0 - 0.05f64.powi(2));
                for &(cp, f8, f10) in &metrics {
                    let ra = -(f8 as f64) / den_a;
                    let rb = f10 as f64 / den_b;
                    let m = ra.max(rb);
                    if m > 1.0 {
                        glyph_scale.insert(cp, 1.0 / m);
                    }
                }
            }
        }
        Some(FontMetrics { adv, space_adv, line_em, outlines, placeholder, ascent_units, descent_units, glyph_scale })
    }

    /// Glyph scale (px per design unit) at a font size: the run scale
    /// from FUN_0047d690, (1-0.15-0.05)·size·4/(ascent+descent) in the
    /// engine's /128 units, i.e. size·0.8/(ascent+descent) in design
    /// units. Advances and outlines use this scale (not size/24576).
    pub fn glyph_scale(&self, size: f64) -> f64 {
        let total = (self.ascent_units + self.descent_units) as f64;
        if total > 0.0 { size * 0.8 / total } else { size / 24576.0 }
    }

    /// Per-glyph Y normalization factor (1.0 when unnormalized).
    pub fn glyph_scale_map(&self, cp: u32) -> f64 {
        self.glyph_scale.get(&cp).copied().unwrap_or(1.0)
    }

    /// True when this face has a real (non-placeholder) outline for cp.
    pub fn has_glyph(&self, cp: u32) -> bool {
        self.outlines.contains_key(&cp) && !self.placeholder.contains(&cp)
    }
}

/// Compose base + combining-mark sequences (U+0300..U+036F) into the
/// precomposed Latin letters the .mvec faces carry (the faces have no
/// combining-mark glyphs; the original UTF-8 decoder FUN_00479cd0 feeds
/// codepoints straight to glyph lookup).
pub fn normalize_accents(s: &str) -> String {
    fn compose(base: char, mark: char) -> Option<char> {
        let c = match (base, mark) {
            ('a', '\u{300}') => 'à',
            ('a', '\u{301}') => 'á',
            ('a', '\u{302}') => 'â',
            ('a', '\u{303}') => 'ã',
            ('a', '\u{308}') => 'ä',
            ('a', '\u{30a}') => 'å',
            ('e', '\u{300}') => 'è',
            ('e', '\u{301}') => 'é',
            ('e', '\u{302}') => 'ê',
            ('e', '\u{308}') => 'ë',
            ('i', '\u{300}') => 'ì',
            ('i', '\u{301}') => 'í',
            ('i', '\u{302}') => 'î',
            ('i', '\u{308}') => 'ï',
            ('o', '\u{300}') => 'ò',
            ('o', '\u{301}') => 'ó',
            ('o', '\u{302}') => 'ô',
            ('o', '\u{303}') => 'õ',
            ('o', '\u{308}') => 'ö',
            ('u', '\u{300}') => 'ù',
            ('u', '\u{301}') => 'ú',
            ('u', '\u{302}') => 'û',
            ('u', '\u{308}') => 'ü',
            ('y', '\u{301}') => 'ý',
            ('y', '\u{308}') => 'ÿ',
            ('n', '\u{303}') => 'ñ',
            ('c', '\u{327}') => 'ç',
            ('A', '\u{300}') => 'À',
            ('A', '\u{301}') => 'Á',
            ('A', '\u{302}') => 'Â',
            ('A', '\u{303}') => 'Ã',
            ('A', '\u{308}') => 'Ä',
            ('A', '\u{30a}') => 'Å',
            ('E', '\u{300}') => 'È',
            ('E', '\u{301}') => 'É',
            ('E', '\u{302}') => 'Ê',
            ('E', '\u{308}') => 'Ë',
            ('I', '\u{300}') => 'Ì',
            ('I', '\u{301}') => 'Í',
            ('I', '\u{302}') => 'Î',
            ('I', '\u{308}') => 'Ï',
            ('O', '\u{300}') => 'Ò',
            ('O', '\u{301}') => 'Ó',
            ('O', '\u{302}') => 'Ô',
            ('O', '\u{303}') => 'Õ',
            ('O', '\u{308}') => 'Ö',
            ('U', '\u{300}') => 'Ù',
            ('U', '\u{301}') => 'Ú',
            ('U', '\u{302}') => 'Û',
            ('U', '\u{308}') => 'Ü',
            ('Y', '\u{301}') => 'Ý',
            ('N', '\u{303}') => 'Ñ',
            ('C', '\u{327}') => 'Ç',
            _ => return None,
        };
        Some(c)
    }
    let mut out: Vec<char> = Vec::with_capacity(s.len());
    for ch in s.chars() {
        if ('\u{300}'..='\u{36f}').contains(&ch) {
            if let Some(&base) = out.last()
                && let Some(comp) = compose(base, ch)
            {
                *out.last_mut().unwrap() = comp;
                continue;
            }
            // unknown combining sequence: drop the mark (no glyph exists)
            continue;
        }
        out.push(ch);
    }
    out.into_iter().collect()
}

/// Decode one glyph outline stream (FUN_004a8020 opcode switch).
/// Returns color-grouped segment lists in stream order.
fn parse_outline(d: &[u8]) -> Option<Vec<(Option<[u8; 3]>, Vec<OutlineSeg>)>> {
    use OutlineSeg::*;
    let s16 = |i: usize| -> f32 { i16::from_le_bytes([d[i], d[i + 1]]) as f32 };
    let mut groups: Vec<(Option<[u8; 3]>, Vec<OutlineSeg>)> = Vec::new();
    let mut cur_color: Option<[u8; 3]> = None;
    let mut segs: Vec<OutlineSeg> = Vec::new();
    let mut i = 0usize;
    while i < d.len() {
        match d[i] {
            1 => {
                // contour start: flush current path segment list marker via Move on next op4;
                // geometry unaffected (canvas starts new subpath at next move)
                i += 1;
            }
            2 | 3 => {
                i += 2;
            }
            4 => {
                if i + 5 > d.len() {
                    break;
                }
                segs.push(Move(s16(i + 1), s16(i + 3)));
                i += 5;
            }
            5 => {
                if i + 5 > d.len() {
                    break;
                }
                segs.push(Line(s16(i + 1), s16(i + 3)));
                i += 5;
            }
            6 => {
                if i + 9 > d.len() {
                    break;
                }
                segs.push(Quad(s16(i + 1), s16(i + 3), s16(i + 5), s16(i + 7)));
                i += 9;
            }
            7 => {
                if i + 4 > d.len() {
                    break;
                }
                if !segs.is_empty() {
                    groups.push((cur_color.take(), std::mem::take(&mut segs)));
                }
                cur_color = Some([d[i + 1], d[i + 2], d[i + 3]]);
                i += 4;
            }
            8 => break,
            _ => break,
        }
    }
    if !segs.is_empty() {
        groups.push((cur_color, segs));
    }
    if groups.is_empty() { None } else { Some(groups) }
}

pub struct Assets {
    /// lowercased logical path (with extension) -> web-relative file
    index: HashMap<String, String>,
    /// lowercase anim key (no extension) -> anim
    pub anims: HashMap<String, AnimDef>,
    /// font basename ("monotype_corsiva"/"arial"/"comic_book") -> metrics
    pub fonts: HashMap<String, FontMetrics>,
    images: Rc<RefCell<HashMap<String, Option<ImageBitmap>>>>,
    requested: Rc<RefCell<HashSet<String>>>,
    window: Window,
    /// background preload queue (see `preload_all_images`)
    background: Rc<RefCell<std::collections::VecDeque<String>>>,
    in_flight: Rc<std::cell::Cell<usize>>,
}

/// Background preloads run at most this many fetches at once, so images
/// the current screen asks for (fetched immediately) are not starved.
const BACKGROUND_FETCHES: usize = 6;

/// Start background fetches up to the limit; each completion pulls the next.
fn pump_background(
    window: &Window,
    images: &Rc<RefCell<HashMap<String, Option<ImageBitmap>>>>,
    requested: &Rc<RefCell<HashSet<String>>>,
    queue: &Rc<RefCell<std::collections::VecDeque<String>>>,
    in_flight: &Rc<std::cell::Cell<usize>>,
) {
    while in_flight.get() < BACKGROUND_FETCHES {
        let Some(file) = queue.borrow_mut().pop_front() else { return };
        if !requested.borrow_mut().insert(file.clone()) {
            continue; // already fetched on demand
        }
        in_flight.set(in_flight.get() + 1);
        let (window, images, requested, queue, in_flight) =
            (window.clone(), images.clone(), requested.clone(), queue.clone(), in_flight.clone());
        let url = format!("assets/{file}");
        spawn_local(async move {
            let bmp = load_image_bitmap(&window, &url).await;
            images.borrow_mut().insert(file_key(&url), bmp);
            in_flight.set(in_flight.get() - 1);
            pump_background(&window, &images, &requested, &queue, &in_flight);
        });
    }
}

fn norm(p: &str) -> String {
    let mut s = p.replace('\\', "/");
    if let Some(rest) = s.strip_prefix("assets/") {
        s = rest.to_string();
    }
    s
}

impl Assets {
    pub fn new(window: Window, index_json: &str, anims: HashMap<String, AnimDef>) -> Self {
        let raw: HashMap<String, Option<String>> = serde_json::from_str(index_json).unwrap_or_default();
        let mut index = HashMap::new();
        for (k, v) in raw {
            if let Some(v) = v {
                index.insert(k.to_lowercase(), v);
            }
        }
        let anims = anims.into_iter().map(|(k, v)| (k.to_lowercase(), v)).collect();
        Assets {
            index,
            anims,
            fonts: HashMap::new(),
            images: Rc::new(RefCell::new(HashMap::new())),
            requested: Rc::new(RefCell::new(HashSet::new())),
            window,
            background: Rc::new(RefCell::new(std::collections::VecDeque::new())),
            in_flight: Rc::new(std::cell::Cell::new(0)),
        }
    }

    /// Resolve a logical asset path to a web-relative file path.
    pub fn resolve(&self, logical: &str) -> Option<String> {
        let n = norm(logical);
        let lower = n.to_lowercase();
        if let Some(v) = self.index.get(&lower) {
            return Some(v.clone());
        }
        for ext in [".png", ".jpg", ".jpeg", ".m4a", ".ogg"] {
            if lower.ends_with(ext) {
                break;
            }
            if let Some(v) = self.index.get(&format!("{lower}{ext}")) {
                return Some(v.clone());
            }
            if let Some(v) = self.index.get(&format!("{lower}.xml")) {
                let _ = v;
            }
        }
        None
    }

    /// Logical paths of every sound effect (for preloading).
    pub fn sfx_paths(&self) -> Vec<String> {
        self.index.keys().filter(|k| k.starts_with("audio/sfx/")).cloned().collect()
    }

    pub fn resolve_audio(&self, logical: &str) -> Option<String> {
        let n = norm(logical);
        let lower = n.to_lowercase();
        if let Some(v) = self.index.get(&lower) {
            return Some(v.clone());
        }
        if lower.ends_with(".ogg") {
            let m4a = format!("{}.m4a", &lower[..lower.len() - 4]);
            if let Some(v) = self.index.get(&m4a) {
                return Some(v.clone());
            }
        }
        self.resolve(logical)
    }

    pub fn anim(&self, logical: &str) -> Option<&AnimDef> {
        let mut n = norm(logical).to_lowercase();
        for suf in [".xml", ".png", ".jpg"] {
            if let Some(stripped) = n.strip_suffix(suf) {
                n = stripped.to_string();
            }
        }
        self.anims.get(&n)
    }

    /// Kick off loading an image (once). Returns the cache key.
    pub fn request(&self, logical: &str) -> Option<String> {
        let file = self.resolve(logical)?;
        {
            let mut req = self.requested.borrow_mut();
            if req.contains(&file) {
                // Retry a load that already failed (stored None):
                // without this a transient fetch failure makes the
                // asset permanently invisible (empty bubbles etc.).
                let failed = matches!(self.images.borrow().get(&file), Some(None));
                if !failed {
                    return Some(file);
                }
                self.images.borrow_mut().remove(&file);
            }
            req.insert(file.clone());
        }
        let window = self.window.clone();
        let images = self.images.clone();
        let url = format!("assets/{file}");
        spawn_local(async move {
            let bmp = load_image_bitmap(&window, &url).await;
            images.borrow_mut().insert(file_key(&url), bmp);
        });
        Some(file)
    }

    pub fn image(&self, logical: &str) -> Option<ImageBitmap> {
        let file = self.resolve(logical)?;
        if !self.requested.borrow().contains(&file) {
            self.request(logical);
            return None;
        }
        self.images.borrow().get(&file).cloned().flatten()
    }

    /// Kick off loading every animation sheet, so characters never
    /// pop in/out invisible while walking (original loads eagerly).
    /// Queue every animation sheet for background loading, ahead of the
    /// other images: walking characters must not pop in mid-level.
    pub fn preload_sheets(&self) {
        let sheets: Vec<String> =
            self.anims.values().filter_map(|a| a.sheet.as_deref()).filter_map(|s| self.resolve(s)).collect();
        self.queue_background(sheets);
    }

    /// Queue every indexed image (png/jpg) for background loading, like
    /// the original's eager load, without competing with on-demand images.
    pub fn preload_all_images(&self) {
        let files: Vec<String> = self
            .index
            .iter()
            .filter(|(k, _)| k.ends_with(".png") || k.ends_with(".jpg") || k.ends_with(".jpeg"))
            .map(|(_, v)| v.clone())
            .collect();
        self.queue_background(files);
    }

    fn queue_background(&self, files: Vec<String>) {
        self.background.borrow_mut().extend(files);
        pump_background(&self.window, &self.images, &self.requested, &self.background, &self.in_flight);
    }
}

fn file_key(url: &str) -> String {
    url.trim_start_matches("/assets/").trim_start_matches("assets/").trim_start_matches('/').to_string()
}

pub async fn load_image_bitmap(window: &Window, url: &str) -> Option<ImageBitmap> {
    let resp_val = window.fetch_with_str(url).await.ok()?;
    let resp: web_sys::Response = resp_val.dyn_into().ok()?;
    // a 404 page is still a resolved fetch: never treat it as the asset
    if !resp.ok() {
        return None;
    }
    let blob_promise: Promise = resp.blob().ok()?;
    let blob_val = JsFuture::from(blob_promise).await.ok()?;
    let blob: web_sys::Blob = blob_val.dyn_into().ok()?;
    let bmp_promise = window.create_image_bitmap_with_blob(&blob).ok()?;
    let bmp_val = JsFuture::from(bmp_promise).await.ok()?;
    bmp_val.dyn_into().ok()
}

pub async fn fetch_text(window: &Window, url: &str) -> Option<String> {
    let resp_val = window.fetch_with_str(url).await.ok()?;
    let resp: web_sys::Response = resp_val.dyn_into().ok()?;
    // a 404 page is still a resolved fetch: never treat it as the asset
    if !resp.ok() {
        return None;
    }
    let text_promise: Promise = resp.text().ok()?;
    let val = JsFuture::from(text_promise).await.ok()?;
    val.as_string()
}

pub async fn fetch_bytes(window: &Window, url: &str) -> Option<js_sys::Uint8Array> {
    let resp_val = window.fetch_with_str(url).await.ok()?;
    let resp: web_sys::Response = resp_val.dyn_into().ok()?;
    // a 404 page is still a resolved fetch: never treat it as the asset
    if !resp.ok() {
        return None;
    }
    let buf_promise: Promise = resp.array_buffer().ok()?;
    let val = JsFuture::from(buf_promise).await.ok()?;
    Some(js_sys::Uint8Array::new(&val))
}
