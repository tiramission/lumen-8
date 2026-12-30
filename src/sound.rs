//! Host bridge: sound output and clipboard copy.
//! On wasm these call two tiny JS imports; natively they are no-ops.

#[cfg(target_arch = "wasm32")]
#[link(wasm_import_module = "env")]
extern "C" {
    fn host_sound(freq: u32, dur_ms: u32, wave: u32, vol: u32);
    fn host_copy(ptr: *const u8, len: u32);
}

pub fn emit(freq: u16, dur_frames: u8, wave: u8, vol: u8) {
    #[cfg(target_arch = "wasm32")]
    unsafe {
        host_sound(freq as u32, dur_frames as u32 * 16, wave as u32, vol as u32);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = (freq, dur_frames, wave, vol);
    }
}

pub fn copy(text: &str) {
    #[cfg(target_arch = "wasm32")]
    unsafe {
        host_copy(text.as_ptr(), text.len() as u32);
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        let _ = text;
    }
}
