//! 设置窗口的三种材质（基于 `window-vibrancy`）：
//! - `light`：浅色白亚克力——原生 Acrylic 背景，前端叠一层白色半透明铺底；
//! - `dark` ：暗色云母——Windows 11 Mica（暗色）；旧系统回退为暗色 Acrylic；
//! - `glass`：40% 透明玻璃——原生模糊 + 冷色着色，tint alpha = 102/255 ≈ 40%。
//!
//! 返回实际生效的原生材质名；失败时由前端切到不透明回退配色。

use tauri::WebviewWindow;

pub const LIGHT: &str = "light";
pub const DARK: &str = "dark";
pub const GLASS: &str = "glass";
/// 玻璃风格的着色透明度：102 / 255 ≈ 40%。
pub const GLASS_TINT_ALPHA: u8 = 102;
/// 浅色亚克力的白色铺底（半透明）。
pub const LIGHT_TINT: (u8, u8, u8, u8) = (250, 250, 252, 200);
/// 暗色回退 Acrylic 的冷灰铺底。
pub const DARK_TINT: (u8, u8, u8, u8) = (18, 19, 24, 220);
/// 玻璃风格的冷色着色（R, G, B, A=40%）。
pub const GLASS_TINT: (u8, u8, u8, u8) = (22, 28, 40, GLASS_TINT_ALPHA);

/// 未知取值一律回退到暗色，保证与旧配置兼容。
#[must_use]
pub fn normalize(style: &str) -> &'static str {
    let s = style.trim().to_ascii_lowercase();
    if s == LIGHT {
        LIGHT
    } else if s == GLASS {
        GLASS
    } else {
        DARK
    }
}

#[cfg(windows)]
#[must_use]
pub fn apply(window: &WebviewWindow, style: &str) -> Result<&'static str, String> {
    use window_vibrancy::{
        apply_acrylic, apply_blur, apply_mica, clear_acrylic, clear_blur, clear_mica,
    };

    let style = normalize(style);
    // 先清掉上一种材质，避免云母 / 亚克力 / 模糊互相叠加。
    let _ = clear_blur(window);
    let _ = clear_mica(window);
    let _ = clear_acrylic(window);

    match style {
        LIGHT => {
            // apply_mica(Some(false)) 先把沉浸式标题栏切到浅色；即便旧系统不支持云母，
            // 后面的 apply_acrylic 仍会走 Win10 的 Acrylic 分支。
            let _ = apply_mica(window, Some(false));
            apply_acrylic(window, Some(LIGHT_TINT))
                .map(|()| "acrylic")
                .map_err(|e| e.to_string())
        }
        // Windows 11 上 SWCA 的 BLURBEHIND 会退化成近乎不透明的暗色；优先用 Acrylic
        // （真实桌面模糊，Win11 走 DWMWA_SYSTEMBACKDROP_TYPE=TRANSIENTWINDOW），
        // 只有 Acrylic 不可用时才退回旧式模糊。
        GLASS => match apply_acrylic(window, Some(GLASS_TINT)) {
            Ok(()) => Ok("acrylic"),
            Err(_) => apply_blur(window, Some(GLASS_TINT))
                .map(|()| "blur")
                .map_err(|e| e.to_string()),
        },
        _ => match apply_mica(window, Some(true)) {
            Ok(()) => Ok("mica"),
            // Windows 10 没有云母：回退为暗色 Acrylic。
            Err(_) => apply_acrylic(window, Some(DARK_TINT))
                .map(|()| "acrylic")
                .map_err(|e| e.to_string()),
        },
    }
}

#[cfg(not(windows))]
#[must_use]
pub fn apply(_window: &WebviewWindow, style: &str) -> Result<&'static str, String> {
    Err(format!(
        "当前系统不支持原生窗口材质（{}）",
        normalize(style)
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_accepts_three_styles_and_falls_back_to_dark() {
        assert_eq!(normalize("light"), LIGHT);
        assert_eq!(normalize(" DARK "), DARK);
        assert_eq!(normalize("glass"), GLASS);
        assert_eq!(normalize("unknown"), DARK);
        assert_eq!(normalize(""), DARK);
    }

    #[test]
    fn glass_tint_is_forty_percent() {
        assert_eq!(GLASS_TINT.3, 102);
        assert!((f32::from(GLASS_TINT.3) / 255.0 - 0.40).abs() < 0.001);
    }
}
