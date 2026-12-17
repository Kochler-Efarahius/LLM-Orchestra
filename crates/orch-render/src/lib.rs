//! orch-render：wgpu 渲染——预览与离屏共用同一管线；全部角色图层入纹理图集、
//! 按图集合批。

// 占位引用：把声明的架构依赖边固定进代码，真实实现落地前保持依赖不悬空。
use orch_core as _;
use orch_rig as _;
use orch_scene as _;

pub mod headless;
pub mod stage;

pub use headless::{
    PixelRect, alpha_test_layout, render_alpha_test_frame, render_test_frame, save_png_rgba8,
};
pub use stage::{install_stage_resources, paint_callback};

/// 占位探针：确认 crate 已接入 workspace。
pub fn orch_render_is_alive() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_is_alive() {
        assert!(orch_render_is_alive());
    }
}
