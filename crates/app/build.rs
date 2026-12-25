use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=ui/app-icon.png");
    println!("cargo:rerun-if-changed=res/app.rc");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_windows_resources();
    }
    #[cfg(feature = "gpui-gui")]
    {
        println!("cargo:rerun-if-changed=ui/wordmark-black.png");
        let mut wordmark = image::open("ui/wordmark-black.png")
            .expect("failed to decode wordmark")
            .into_rgba8();
        for pixel in wordmark.pixels_mut() {
            if pixel.0[..3] == [0, 0, 0] {
                pixel.0[..3].fill(255);
            }
        }
        let out_dir = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
        wordmark
            .save(out_dir.join("wordmark-white.png"))
            .expect("failed to save dark-theme wordmark");
    }
}

fn embed_windows_resources() {
    let ico = PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("app-icon.ico");
    generate_ico(Path::new("ui/app-icon.png"), &ico);
    let version = env!("CARGO_PKG_VERSION");
    let macros = [
        format!("APP_ICON=\"{}\"", ico.to_str().unwrap().replace('\\', "/")),
        format!("VERSION_MAJOR={}", env!("CARGO_PKG_VERSION_MAJOR")),
        format!("VERSION_MINOR={}", env!("CARGO_PKG_VERSION_MINOR")),
        format!("VERSION_PATCH={}", env!("CARGO_PKG_VERSION_PATCH")),
        format!("APP_VERSION=\"{version}\""),
        format!("APP_DESCRIPTION=\"{}\"", env!("CARGO_PKG_DESCRIPTION")),
    ];
    embed_resource::compile("res/app.rc", macros)
        .manifest_optional()
        .expect("failed to embed resources");
}

fn generate_ico(png: &Path, ico: &Path) {
    let img = image::open(png).expect("failed to decode ui/app-icon.png");
    let rgba = img.to_rgba8();
    let mut file = std::io::BufWriter::new(
        std::fs::File::create(ico).expect("failed to create ui/app-icon.ico"),
    );
    // A single 192px PNG frame is invisible in Explorer's small sizes, so emit
    // the standard sizes Windows actually asks for.
    let mut frames = Vec::new();
    for size in [16u32, 24, 32, 48, 64, 128, 256] {
        let resized = if size == 256 && rgba.width() == 256 && rgba.height() == 256 {
            rgba.clone()
        } else {
            image::imageops::resize(&rgba, size, size, image::imageops::FilterType::Lanczos3)
        };
        let frame = image::codecs::ico::IcoFrame::as_png(
            resized.as_raw(),
            resized.width(),
            resized.height(),
            image::ExtendedColorType::Rgba8,
        )
        .expect("failed to encode ico frame");
        frames.push(frame);
    }
    image::codecs::ico::IcoEncoder::new(&mut file)
        .encode_images(&frames)
        .expect("failed to encode .ico");
    std::io::Write::flush(&mut file).expect("failed to flush .ico");
}
