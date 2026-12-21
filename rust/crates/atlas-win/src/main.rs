//! The `atlas` binary.
use slint::ComponentHandle;
fn main() -> Result<(), slint::PlatformError> {
    let w = atlas_win::AppWindow::new()?;
    w.run()
}
