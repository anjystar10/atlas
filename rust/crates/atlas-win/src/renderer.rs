//! # Which way to draw: the graphics chip, or the processor
//!
//! Skia draws on the graphics chip (Direct3D on Windows). On a PC without a usable one (a virtual machine, a missing
//! driver) Windows offers a *simulated* chip, WARP, and drawing through it is the worst of both: CI measured the HUD
//! at 340 % of a core and 240 MB that way. Skia's own CPU renderer repaints only what changed and needs a tenth of
//! that, so without a real chip Atlas picks it. The Electron app makes the same check for its orb
//! (`desktop/renderer/orb.js`, `Orb.software`). `SLINT_BACKEND` still overrides the choice.
//!
//! With a real chip neither is plainly better (REVIEW.md P7-R2, R14-R1): the chip's path holds hundreds of MB, the
//! processor's a tenth of that but more processor time while the HUD moves. So it is a setting ([`Draw`]), and
//! `ci/measure-laptop.ps1` measures both.

use slint::winit_030::winit::event::StartCause;
use slint::winit_030::winit::event_loop::ActiveEventLoop;
use slint::winit_030::{CustomApplicationHandler, EventResult};

/// Tells the platform where each pass of the event loop begins and ends. The gate needs it to know that input sent
/// before a pass has been read by its end (`crate::hooks::locked`), and the yes buttons how early a press can have been
/// made (`crate::steady::loop_began`).
struct Passes;

impl CustomApplicationHandler for Passes {
    fn new_events(&mut self, _: &ActiveEventLoop, _: StartCause) -> EventResult {
        crate::hooks::round_began();
        crate::steady::loop_began();
        EventResult::Propagate
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) -> EventResult {
        crate::hooks::round_ended();
        crate::steady::loop_ended();
        EventResult::Propagate
    }
}

/// Which renderer to use.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Draw {
    /// The graphics chip if there is a real one, the processor otherwise.
    #[default]
    Auto,
    /// The processor, whatever the PC has (Me → Look, "Draw on the Processor").
    Cpu,
    /// The graphics chip, even a simulated one (for measuring).
    Gpu,
}

impl Draw {
    /// "cpu", "gpu" or "auto" (the `--renderer` option).
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "auto" => Some(Self::Auto),
            "cpu" => Some(Self::Cpu),
            "gpu" => Some(Self::Gpu),
            _ => None,
        }
    }

    fn on_processor(self) -> bool {
        match self {
            Self::Cpu => true,
            Self::Gpu => false,
            #[cfg(windows)]
            Self::Auto => !imp::has_graphics_chip(),
            #[cfg(not(windows))]
            Self::Auto => false,
        }
    }
}

/// Sets up the window system and chooses the renderer. Call once, before the first window; without it the gate
/// can't tell when input has been read, so don't start the app if it fails.
pub fn choose(draw: Draw) -> Result<(), slint::PlatformError> {
    // names not set here come from `SLINT_BACKEND`, if it's set
    let selector = slint::BackendSelector::new().with_winit_custom_application_handler(Passes);
    #[cfg(windows)]
    let selector = selector.with_winit_event_loop_builder(crate::presses::event_loop());
    let selector = if std::env::var_os("SLINT_BACKEND").is_none() && draw.on_processor() {
        selector.backend_name("winit".into()).renderer_name("skia-software".into())
    } else {
        selector
    };
    selector.select()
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
            unsafe { a.GetDesc1() }.is_ok_and(|d| {
                // Windows doesn't flag its "Basic Render Driver" when it's the only adapter; 1414:8C is its id
                d.Flags & software == 0 && (d.VendorId, d.DeviceId) != (0x1414, 0x8C)
            })
        })
    }
}
