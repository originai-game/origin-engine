//! The runtime's hooks on the web host: the JavaScript dispatcher, what
//! the Worker fetched or decoded for the engine, and this thread's clocks.

use crate::assets::{
    drop_textures, is_model, is_sound_chunk, is_stream_pack, is_video_chunk, is_video_stream,
};
use crate::{
    DECODED_IMAGES, FETCHER, FILES, IMAGE_DECODER, INFLATED, INFLATER, ORPHANED, PERFORMANCE,
    REQUESTED, VIDEO,
};
use og_api::wire;
use og_runtime::{Dispatch, Fetch, Hooks};
use wasm_bindgen::prelude::*;

/// Calls the installed JavaScript dispatcher.
pub(crate) struct WebHooks {
    pub dispatcher: js_sys::Function,
}

impl Hooks for WebHooks {
    fn pump_platform(&self, pump: &Dispatch) -> Result<(), String> {
        self.dispatch(pump).map(|_| ())
    }

    fn dispatch(&self, call: &Dispatch) -> Result<serde_json::Value, String> {
        let args = js_sys::Array::new();
        for v in [
            JsValue::from(call.kind),
            JsValue::from(call.engine),
            JsValue::from(call.id),
            JsValue::from(call.query),
            JsValue::from(call.tick),
            JsValue::from(call.dt),
            JsValue::from(call.elapsed),
            js_sys::Uint8Array::from(call.payload.as_slice()).into(),
        ] {
            args.push(&v);
        }
        let answer = self
            .dispatcher
            .apply(&JsValue::NULL, &args)
            .map_err(|e| format!("{e:?}"))?;
        if !answer.is_instance_of::<js_sys::Uint8Array>() {
            return Err("dispatcher must return OGWire bytes".into());
        }
        Dispatch::answer(&js_sys::Uint8Array::new(&answer).to_vec())
    }

    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        // One-shot files are taken, not copied, so video chunks, sound chunks,
        // stream indices, packs and models never pile up in the wasm heap (and
        // transient fetch failures can retry cleanly).
        let known = if is_stream_pack(path)
            || is_sound_chunk(path)
            || is_video_chunk(path)
            || is_video_stream(path)
            || is_model(path)
            || path.ends_with("/motion/model.ogb")
            || (path.contains("#mips.") && path.ends_with(".ogb"))
        {
            FILES.with(|f| f.borrow_mut().remove(path))
        } else {
            FILES.with(|f| f.borrow().get(path).cloned())
        };
        match known {
            Some((_, Ok(bytes))) => Fetch::Ready(bytes),
            Some((_, Err(e))) => Fetch::Failed(e),
            None => request(path, None),
        }
    }

    fn fetching(&self, path: &str) -> bool {
        // Landed (or failed) is for read_asset to take: never taken here.
        if FILES.with(|f| f.borrow().contains_key(path)) {
            return false;
        }
        matches!(request(path, None), Fetch::Pending)
    }

    fn read_content(&self, path: &str, integrity: &str) -> Fetch<Vec<u8>> {
        // Read once by the engine, which keeps what it needs: taken, never
        // kept in the wasm heap beside its copy, and fetched again (a
        // failure too) the next time it is asked for. When an SRI integrity
        // pin is required, never serve bytes cached without that exact pin.
        let want = (!integrity.is_empty()).then_some(integrity);
        match FILES.with(|f| f.borrow_mut().remove(path)) {
            Some((pin, Ok(bytes))) if want.is_none() || pin.as_deref() == want => {
                Fetch::Ready(bytes)
            }
            Some((_, Ok(_))) => request(path, want),
            Some((_, Err(e))) => Fetch::Failed(e),
            None => request(path, want),
        }
    }

    fn read_progress(&self, path: &str) -> Option<(f64, f64)> {
        crate::PROGRESS.with(|p| p.borrow().get(path).copied())
    }

    fn loading(&self, engine: u32, stage: &str, fraction: f64, label: &str) {
        crate::LOADING.with(|l| {
            if let Some((report, _)) = &*l.borrow() {
                let args = js_sys::Array::of4(
                    &JsValue::from(engine),
                    &JsValue::from_str(stage),
                    &JsValue::from_f64(fraction),
                    &JsValue::from_str(label),
                );
                let _ = report.apply(&JsValue::NULL, &args);
            }
        });
    }

    fn loading_idle(&self, engine: u32) -> bool {
        crate::LOADING.with(|l| match &*l.borrow() {
            Some((_, idle)) => idle
                .call1(&JsValue::NULL, &JsValue::from(engine))
                .map_or(true, |v| v.as_bool().unwrap_or(true)),
            None => true,
        })
    }

    #[cfg(target_arch = "wasm32")]
    fn texture(
        &self,
        texture: &og_bundle::runtime::CookedTexture,
        formats: Option<&og_render::TextureFormats>,
    ) -> Fetch<og_render::TextureSource> {
        crate::assets::texture(texture, formats)
    }

    #[cfg(target_arch = "wasm32")]
    fn texture_pending(
        &self,
        texture: &og_bundle::runtime::CookedTexture,
        formats: Option<&og_render::TextureFormats>,
    ) -> bool {
        crate::assets::texture_pending(texture, formats)
    }

    fn release_stream(&self, pack: &str, textures: &[String]) {
        FILES.with(|f| f.borrow_mut().remove(pack));
        if REQUESTED.with(|r| r.borrow().contains_key(pack)) {
            // Its textures may still be arriving: dropped when the pack lands.
            ORPHANED.with(|o| o.borrow_mut().insert(pack.to_string(), textures.to_vec()));
        } else {
            drop_textures(textures);
        }
    }

    fn forget_textures(&self, ids: &[String]) {
        drop_textures(ids);
    }

    fn forget_texture_keys(&self, keys: &[(String, u64)]) {
        crate::assets::drop_texture_keys(keys);
    }

    fn prefetch_modules(&self, modules: &[String]) {
        crate::MODULE_PREFETCHER.with(|f| {
            if let Some(prefetch) = &*f.borrow() {
                let names = wire::encode_value(modules);
                // A failed prefetch is the first call's to load or report.
                let _ = prefetch.call1(&JsValue::NULL, &js_sys::Uint8Array::from(names.as_slice()));
            }
        });
    }

    fn inflate_start(&self, key: u64, zlib: &[u8]) -> bool {
        INFLATER.with(|f| match &*f.borrow() {
            Some(inflate) => inflate
                .call2(
                    &JsValue::NULL,
                    &JsValue::from_f64(key as f64),
                    &js_sys::Uint8Array::from(zlib),
                )
                .is_ok(),
            None => false,
        })
    }

    fn inflate_take(&self, key: u64) -> Fetch<Vec<u8>> {
        match INFLATED.with(|m| m.borrow_mut().remove(&key)) {
            Some(Ok(bytes)) => Fetch::Ready(bytes),
            Some(Err(e)) => Fetch::Failed(e),
            None => Fetch::Pending,
        }
    }

    fn image_decode_start(&self, key: u64, bytes: &[u8]) -> bool {
        IMAGE_DECODER.with(|f| match &*f.borrow() {
            Some(decode) => decode
                .call2(
                    &JsValue::NULL,
                    &JsValue::from_f64(key as f64),
                    &js_sys::Uint8Array::from(bytes),
                )
                .is_ok(),
            None => false,
        })
    }

    fn image_decode_take(&self, key: u64) -> Fetch<og_runtime::Decoded> {
        match DECODED_IMAGES.with(|m| m.borrow_mut().remove(&key)) {
            Some(Ok(d)) => Fetch::Ready(d),
            Some(Err(e)) => Fetch::Failed(e),
            None => Fetch::Pending,
        }
    }

    fn now_ms(&self) -> f64 {
        clock_ms()
    }

    fn video_decoder(&self) -> og_runtime::VideoDecoder {
        VIDEO
            .with(|v| v.borrow().as_ref().map(|h| h.decoder.clone()))
            .unwrap_or_default()
    }

    #[cfg(target_arch = "wasm32")]
    fn video_stream(
        &self,
        stream: u64,
        size: (u32, u32),
        codec: &str,
        config: &[u8],
        table: &[u32],
        chunk_frames: u32,
    ) -> bool {
        VIDEO.with(|v| {
            let Some(h) = &*v.borrow() else {
                return false;
            };
            let index = wire::encode_value(&wire::WebVideoStreamIndex {
                key: stream as f64,
                width: size.0,
                height: size.1,
                codec: codec.to_string(),
                config: config.to_vec(),
                table: table.to_vec(),
                chunk_frames,
            });
            h.stream
                .call1(&JsValue::NULL, &js_sys::Uint8Array::from(index.as_slice()))
                .ok()
                .and_then(|r| r.as_bool())
                .unwrap_or(false)
        })
    }

    #[cfg(target_arch = "wasm32")]
    fn video_chunk(&self, stream: u64, n: u32, data: Option<&[u8]>) {
        VIDEO.with(|v| {
            let Some(h) = &*v.borrow() else { return };
            let data = match data {
                Some(d) => JsValue::from(js_sys::Uint8Array::from(d)),
                None => JsValue::NULL,
            };
            let _ = h.chunk.call3(
                &JsValue::NULL,
                &JsValue::from_f64(stream as f64),
                &JsValue::from(n),
                &data,
            );
        })
    }

    #[cfg(target_arch = "wasm32")]
    fn video_frame(
        &self,
        stream: u64,
        player: u64,
        frame: u32,
        looped: bool,
    ) -> Option<og_render::wgpu::web_sys::VideoFrame> {
        VIDEO.with(|v| {
            let h = v.borrow().as_ref().cloned()?;
            let args = js_sys::Array::of4(
                &JsValue::from_f64(stream as f64),
                &JsValue::from_f64(player as f64),
                &JsValue::from(frame),
                &JsValue::from_bool(looped),
            );
            let f = h.frame.apply(&JsValue::NULL, &args).ok()?;
            (!f.is_null() && !f.is_undefined()).then(|| f.unchecked_into())
        })
    }

    #[cfg(target_arch = "wasm32")]
    fn video_close(&self, player: u64) {
        VIDEO.with(|v| {
            let Some(h) = &*v.borrow() else { return };
            let _ = h
                .close
                .call1(&JsValue::NULL, &JsValue::from_f64(player as f64));
        });
    }

    #[cfg(target_arch = "wasm32")]
    fn video_error(&self, stream: u64, player: u64) -> Option<String> {
        VIDEO.with(|v| {
            let h = v.borrow().as_ref().cloned()?;
            let r = h
                .error
                .call2(
                    &JsValue::NULL,
                    &JsValue::from_f64(stream as f64),
                    &JsValue::from_f64(player as f64),
                )
                .ok()?;
            r.as_string().filter(|s| !s.is_empty())
        })
    }
}

/// This thread's `performance.now()` (each Worker has its own, from its own
/// origin), or the date where there is none: the hooks' clock and
/// og-physics's for its per-phase stats, which a step on the lanes times on
/// the pool Worker it runs on.
pub(crate) fn clock_ms() -> f64 {
    PERFORMANCE.with(|p| match p {
        Some((performance, now)) => now
            .call0(performance)
            .ok()
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0),
        None => js_sys::Date::now(),
    })
}

/// The page's time in milliseconds, alike on every Worker
/// (`performance.timeOrigin + performance.now()`): og-lanes' trace clock,
/// since each pool Worker's `performance.now()` counts from its own start.
pub(crate) fn epoch_ms() -> f64 {
    PERFORMANCE.with(|p| match p {
        Some((performance, now)) => {
            let origin = js_sys::Reflect::get(performance, &JsValue::from_str("timeOrigin"))
                .ok()
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            origin
                + now
                    .call0(performance)
                    .ok()
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0)
        }
        None => js_sys::Date::now(),
    })
}

/// Asks the Worker's fetcher for `path` once (against `integrity`, which
/// the fetcher checks: src/web/boot.ts), `Pending` until it lands.
fn request(path: &str, integrity: Option<&str>) -> Fetch<Vec<u8>> {
    FETCHER.with(|f| match &*f.borrow() {
        Some(fetch) => {
            // A pack let go of in flight is wanted again: kept when it lands.
            ORPHANED.with(|o| o.borrow_mut().remove(path));
            let want = integrity.map(str::to_owned);
            let should_send = REQUESTED.with(|r| {
                let mut map = r.borrow_mut();
                match map.get(path) {
                    Some(existing) if want.is_none() || existing == &want => false,
                    _ => {
                        map.insert(path.to_string(), want.clone());
                        true
                    }
                }
            });
            if should_send
                && let Err(e) = fetch.call2(
                    &JsValue::NULL,
                    &JsValue::from_str(path),
                    &integrity.map_or(JsValue::UNDEFINED, JsValue::from_str),
                )
            {
                REQUESTED.with(|r| r.borrow_mut().remove(path));
                return Fetch::Failed(format!("{path}: the fetcher threw {e:?}"));
            }
            Fetch::Pending
        }
        None => Fetch::Failed(format!(
            "{path} was not fetched: the Worker fetches the game's cooked bundle before the engine starts"
        )),
    })
}
