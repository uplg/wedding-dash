//! WebAudio engine: SFX one-shots from decoded AudioBuffers, looping music
//! track through its own gain node. Music is "queued" by logical path and
//! starts automatically once its buffer has decoded (checked every frame).

use crate::assets::Assets;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{AudioBuffer, AudioBufferSourceNode, AudioContext, GainNode};

pub struct AudioEngine {
    ctx: RefCell<Option<AudioContext>>,
    buffers: Rc<RefCell<HashMap<String, Option<AudioBuffer>>>>,
    requested: Rc<RefCell<HashSet<String>>>,
    music_gain: RefCell<Option<GainNode>>,
    sfx_gain: RefCell<Option<GainNode>>,
    music_source: RefCell<Option<AudioBufferSourceNode>>,
    desired_music: RefCell<String>,
    playing_music: RefCell<String>,
    sfx_preloaded: std::cell::Cell<bool>,
    pub music_volume: f64,
    pub sfx_volume: f64,
    pub muted: bool,
}

impl AudioEngine {
    pub fn new() -> Self {
        AudioEngine {
            ctx: RefCell::new(None),
            buffers: Rc::new(RefCell::new(HashMap::new())),
            requested: Rc::new(RefCell::new(HashSet::new())),
            music_gain: RefCell::new(None),
            sfx_gain: RefCell::new(None),
            music_source: RefCell::new(None),
            desired_music: RefCell::new(String::new()),
            playing_music: RefCell::new(String::new()),
            sfx_preloaded: std::cell::Cell::new(false),
            music_volume: 0.7,
            sfx_volume: 0.9,
            muted: false,
        }
    }

    pub fn ensure(&self) {
        if self.ctx.borrow().is_some() {
            if let Some(ctx) = self.ctx.borrow().as_ref() {
                let _ = ctx.resume();
            }
            return;
        }
        let ctx = match AudioContext::new() {
            Ok(c) => c,
            Err(_) => return,
        };
        if let (Ok(mg), Ok(sg)) = (ctx.create_gain(), ctx.create_gain()) {
            let _ = mg.connect_with_audio_node(&ctx.destination());
            let _ = sg.connect_with_audio_node(&ctx.destination());
            mg.gain().set_value(self.effective_music());
            sg.gain().set_value(self.effective_sfx());
            *self.music_gain.borrow_mut() = Some(mg);
            *self.sfx_gain.borrow_mut() = Some(sg);
        }
        *self.ctx.borrow_mut() = Some(ctx);
    }

    /// Silence everything while the page is hidden.
    pub fn suspend(&self) {
        if let Some(ctx) = self.ctx.borrow().as_ref() {
            let _ = ctx.suspend();
        }
    }

    /// Back on screen. A no-op before the first user gesture (no context
    /// yet); if the browser refuses, the next press resumes via `ensure`.
    pub fn resume(&self) {
        if let Some(ctx) = self.ctx.borrow().as_ref() {
            let _ = ctx.resume();
        }
    }

    /// Fetch and decode every sound effect once the AudioContext exists.
    /// Buffers are otherwise requested on first play, which made the first
    /// occurrence of each effect silent.
    pub fn preload_sfx(&self, assets: &Assets) {
        if self.sfx_preloaded.get() || self.ctx.borrow().is_none() {
            return;
        }
        self.sfx_preloaded.set(true);
        for path in assets.sfx_paths() {
            self.request_buffer(assets, &path);
        }
    }

    fn effective_music(&self) -> f32 {
        if self.muted { 0.0 } else { self.music_volume as f32 }
    }
    fn effective_sfx(&self) -> f32 {
        if self.muted { 0.0 } else { self.sfx_volume as f32 }
    }

    pub fn sync_gains(&self) {
        if let Some(g) = self.music_gain.borrow().as_ref() {
            g.gain().set_value(self.effective_music());
        }
        if let Some(g) = self.sfx_gain.borrow().as_ref() {
            g.gain().set_value(self.effective_sfx());
        }
    }

    fn request_buffer(&self, assets: &Assets, logical: &str) {
        let file = match assets.resolve_audio(logical) {
            Some(f) => f,
            None => return,
        };
        // No AudioContext yet (no user gesture): do NOT mark as requested,
        // or the sound/music would be dropped forever. tick()/play_sfx()
        // will retry once ensure() has created the context.
        let ctx = match self.ctx.borrow().clone() {
            Some(c) => c,
            None => return,
        };
        {
            let mut req = self.requested.borrow_mut();
            if !req.insert(file.clone()) {
                return;
            }
        }
        let buffers = self.buffers.clone();
        let window = web_sys::window().unwrap();
        let url = format!("assets/{file}");
        let key = file.clone();
        spawn_local(async move {
            let bytes = crate::assets::fetch_bytes(&window, &url).await;
            let result = match bytes {
                Some(arr) => match ctx.decode_audio_data(&arr.buffer()) {
                    Ok(p) => match JsFuture::from(p).await {
                        Ok(v) => v.dyn_into::<AudioBuffer>().ok(),
                        Err(_) => None,
                    },
                    Err(_) => None,
                },
                None => None,
            };
            buffers.borrow_mut().insert(key, result);
        });
    }

    fn buffer_for(&self, assets: &Assets, logical: &str) -> Option<AudioBuffer> {
        let file = assets.resolve_audio(logical)?;
        self.buffers.borrow().get(&file).cloned().flatten()
    }

    pub fn play_sfx(&self, assets: &Assets, logical: &str) {
        self.request_buffer(assets, logical);
        let ctx = match self.ctx.borrow().clone() {
            Some(c) => c,
            None => return,
        };
        let buf = match self.buffer_for(assets, logical) {
            Some(b) => b,
            None => return,
        };
        if let (Ok(src), Some(gain)) = (ctx.create_buffer_source(), self.sfx_gain.borrow().clone()) {
            src.set_buffer(Some(&buf));
            let _ = src.connect_with_audio_node(&gain);
            let _ = src.start();
        }
    }

    /// Queue a looping music track (starts once decoded; call tick() per frame).
    pub fn queue_music(&self, assets: &Assets, logical: &str) {
        if self.desired_music.borrow().as_str() == logical {
            return;
        }
        *self.desired_music.borrow_mut() = logical.to_string();
        self.request_buffer(assets, logical);
    }

    pub fn stop_music(&self) {
        *self.desired_music.borrow_mut() = String::new();
        if let Some(prev) = self.music_source.borrow_mut().take() {
            stop_source(&prev);
        }
        *self.playing_music.borrow_mut() = String::new();
    }

    /// Start queued music when its buffer is ready and it isn't playing yet.
    pub fn tick(&self, assets: &Assets) {
        let desired = self.desired_music.borrow().clone();
        if desired.is_empty() || desired == *self.playing_music.borrow() {
            return;
        }
        let ctx = match self.ctx.borrow().clone() {
            Some(c) => c,
            None => return,
        };
        let buf = match self.buffer_for(assets, &desired) {
            Some(b) => b,
            None => {
                // Buffer not fetched yet (e.g. queued before the first
                // user gesture created the AudioContext): fetch it now.
                self.request_buffer(assets, &desired);
                return;
            }
        };
        if let Some(prev) = self.music_source.borrow_mut().take() {
            stop_source(&prev);
        }
        if let (Ok(src), Some(gain)) = (ctx.create_buffer_source(), self.music_gain.borrow().clone()) {
            src.set_buffer(Some(&buf));
            src.set_loop(true);
            let _ = src.connect_with_audio_node(&gain);
            let _ = src.start();
            *self.music_source.borrow_mut() = Some(src);
            *self.playing_music.borrow_mut() = desired;
        }
    }
}

/// Stop and detach a looping source. Disconnecting alone is not enough:
/// a started looping AudioBufferSourceNode keeps running (and stays alive)
/// until stop() is called, so every music change leaked one.
#[allow(deprecated)]
fn stop_source(src: &AudioBufferSourceNode) {
    let _ = src.stop();
    let _ = src.disconnect();
}
