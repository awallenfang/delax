use delax::Delax;
use nice_plug::nice_export_standalone;

pub fn main() {
    #[cfg(target_os = "linux")]
    unsafe {
        std::env::set_var("EGL_PLATFORM", "x11");
    }
    nice_export_standalone::<Delax>();
}
