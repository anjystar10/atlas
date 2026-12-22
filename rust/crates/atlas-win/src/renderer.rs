//! # Which way to draw: the graphics chip, or the processor
//!
//! Skia draws on the graphics chip (Direct3D on Windows). On a PC without a usable one (a virtual machine, a missing
//! driver) Windows offers a *simulated* chip, WARP, and drawing through it is the worst of both: CI measured the HUD
//! at 340 % of a core and 240 MB that way. Skia's own CPU renderer repaints only what changed and needs a tenth of
//! that, so without a real chip Atlas picks it. The Electron app makes the same check for its orb
//! (`desktop/renderer/orb.js`, `Orb.software`). `SLINT_BACKEND` still overrides the choice.

/// Chooses the renderer. Call once, before the first window.
pub fn choose() {
    #[cfg(windows)]
    if std::env::var_os("SLINT_BACKEND").is_none() && !imp::has_graphics_chip() {
        // if this fails, Slint makes its own default choice, which still draws
        let _ =
            slint::BackendSelector::new().backend_name("winit".into()).renderer_name("skia-software".into()).select();
    }
}

#[cfg(windows)]
#[allow(unsafe_code)] // three read-only DXGI calls
mod imp {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE, IDXGIFactory1};

    /// Is there a graphics adapter that isn't simulated? "Yes" if Windows can't say.
    pub fn has_graphics_chip() -> bool {
        // SAFETY: plain COM calls on objects the windows crate keeps alive; no pointers of ours are passed
        let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else { return true };
        let software = DXGI_ADAPTER_FLAG_SOFTWARE.0.cast_unsigned();
        // SAFETY: as above; the enumeration ends at the first index past the last adapter
        (0..).map_while(|i| unsafe { factory.EnumAdapters1(i) }.ok()).any(|a| {
            // SAFETY: as above
            unsafe { a.GetDesc1() }.is_ok_and(|d| d.Flags & software == 0)
        })
    }
}
