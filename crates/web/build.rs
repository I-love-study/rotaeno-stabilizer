use naga::{ShaderStage, back::wgsl, front::glsl, valid};
use std::{env, fs, path::PathBuf};

const HOOK: &str = "../core/src/processing/libplacebo_rotate_v2.hook";

fn main() {
    println!("cargo:rerun-if-changed={HOOK}");
    let hook = fs::read_to_string(HOOK).unwrap();
    assert_eq!(
        hook.matches("//!HOOK MAIN").count(),
        2,
        "expected two hook passes"
    );
    for adapter in ["read_marker_pixel", "cover_color"] {
        assert!(
            hook.contains(&format!("vec3 {adapter}(")),
            "missing {adapter}"
        );
    }
    // The GLSL frontend needs a definition. WebGPU supplies the real
    // read_marker_pixel implementation using texture_external.
    let mut source = String::from(
        "#version 450
vec3 read_marker_pixel(ivec2 p) { return vec3(0.0); }
",
    );
    for section in hook.split("// BEGIN SHARED").skip(1) {
        let (body, _) = section
            .split_once("// END SHARED")
            .expect("unclosed GLSL block");
        source.push_str(body);
    }
    // The GLSL frontend requires main, but WebGPU supplies both entry points.
    source.push_str("void main() {}");
    let mut module = glsl::Frontend::default()
        .parse(&glsl::Options::from(ShaderStage::Fragment), &source)
        .unwrap_or_else(|e| panic!("{}", e.emit_to_string(&source)));
    module.entry_points.clear();
    let info = valid::Validator::new(valid::ValidationFlags::all(), valid::Capabilities::empty())
        .validate(&module)
        .unwrap();
    let mut code = wgsl::write_string(&module, &info, wgsl::WriterFlags::empty()).unwrap();
    // Strip only the two trivial stubs defined above, never shared functions.
    for name in ["read_marker_pixel", "main"] {
        let start = code
            .find(&format!("fn {name}("))
            .expect("missing GLSL stub");
        let end = start + code[start..].find('}').unwrap() + 1;
        code.replace_range(start..end, "");
    }
    for name in [
        "decode_code",
        "rotate_offset",
        "source_coordinates",
        "ring_background",
        "composite",
    ] {
        assert!(
            code.contains(&format!("fn {name}(")),
            "missing shared function {name}"
        );
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("rotate.wgsl"), code).unwrap();

    println!("cargo:rerun-if-changed=../../logo.png");
    image::open("../../logo.png")
        .unwrap()
        .resize_exact(512, 512, image::imageops::FilterType::Lanczos3)
        .save(out.join("icon-512.png"))
        .unwrap();
}
