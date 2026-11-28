//! Backend policy for the `ARMv7` hard-float App Center payload.

pub const POCKETCHIP_BUILD: bool = cfg!(all(
    target_os = "linux",
    target_arch = "arm",
    target_env = "gnu",
    target_abi = "eabihf"
));

/// Set target backend hints before SDL initializes video or chooses a visual.
pub fn configure_sdl_video() -> Result<(), String> {
    if POCKETCHIP_BUILD {
        for (name, value) in [("SDL_VIDEODRIVER", "x11"), ("SDL_VIDEO_X11_FORCE_EGL", "1")] {
            if !sdl2::hint::set_with_priority(name, value, &sdl2::hint::Hint::Override) {
                return Err(pocketchip_error(&format!(
                    "SDL rejected required hint {name}={value}"
                )));
            }
        }
    }
    Ok(())
}

pub fn pocketchip_error(detail: &str) -> String {
    format!(
        "[graphics] {detail}. Places requires App Center's X11 session and the system EGL/GLES Mali/Lima driver. Check DISPLAY, Lima and any LIBGL_ALWAYS_SOFTWARE, GALLIUM_DRIVER, MESA_LOADER_DRIVER_OVERRIDE or SDL_VIDEO_GL_DRIVER overrides. The PocketCHIP build does not fall back to software or desktop GL."
    )
}

/// Classifies the driver-reported lowercase identity, not the requested GL profile.
pub fn software_renderer(renderer_lowercase: &str) -> Option<&'static str> {
    [
        "llvmpipe",
        "softpipe",
        "swrast",
        "swr",
        "swiftshader",
        "mesa offscreen",
        "software rasterizer",
        "software rasteriser",
    ]
    .into_iter()
    .find(|name| renderer_lowercase.contains(name))
}

pub fn validate_pocketchip_context(
    driver: &str,
    renderer: &str,
    version: &str,
) -> Result<(), &'static str> {
    if driver != "x11" {
        return Err("SDL did not select the X11 video driver");
    }
    let major = version
        .strip_prefix("OpenGL ES ")
        .and_then(|number| number.split('.').next())
        .and_then(|major| major.parse::<u32>().ok());
    if major.is_none_or(|major| major < 2) {
        return Err("Driver did not provide an OpenGL ES 2.0-compatible context");
    }
    let renderer = renderer.to_ascii_lowercase();
    if software_renderer(&renderer).is_some() {
        return Err("Driver selected a software rasterizer");
    }
    if !renderer.contains("mali400") && !renderer.contains("mali-400") && !renderer.contains("lima")
    {
        return Err("Driver did not report the PocketCHIP Mali-400/Lima renderer");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pocketchip_requires_x11_gles_and_a_mali_renderer() {
        for renderer in ["Mali400 (Lima)", "Mali-400 MP"] {
            assert_eq!(
                validate_pocketchip_context("x11", renderer, "OpenGL ES 2.0 Mesa 25"),
                Ok(())
            );
        }
        for (driver, renderer, version) in [
            ("wayland", "Mali400 (Lima)", "OpenGL ES 2.0"),
            ("x11", "Mali400 (Lima)", "2.1 Mesa"),
            ("x11", "Mali400 (Lima)", "OpenGL ES-CM 1.1"),
            ("x11", "llvmpipe (LLVM 19.1.7)", "OpenGL ES 3.2 Mesa"),
            ("x11", "SwiftShader (Mali emulation)", "OpenGL ES 3.2"),
            ("x11", "Mesa OffScreen", "OpenGL ES 2.0"),
            ("x11", "unknown GPU", "OpenGL ES 2.0"),
        ] {
            assert!(
                validate_pocketchip_context(driver, renderer, version).is_err(),
                "{renderer}"
            );
        }
    }
}
