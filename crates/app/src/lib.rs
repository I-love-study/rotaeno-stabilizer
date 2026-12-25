pub mod config;
#[cfg(feature = "gpui-gui")]
pub mod gpui_app;
pub mod i18n;

pub use config::Config;

pub fn default_video_output(input: &std::path::Path) -> std::path::PathBuf {
    let mut name = input.file_stem().unwrap_or_default().to_os_string();
    name.push("_out.mp4");
    input.with_file_name(name)
}
