//! orch-ui：egui 界面；自绘舞台通过 PaintCallback 叠加在同一窗口，
//! 界面文字只写键名，文案经 orch-i18n 解析。

// 占位引用：把声明的架构依赖边固定进代码，真实实现落地前保持依赖不悬空。
use orch_core as _;
use orch_i18n as _;
use orch_render as _;
use orch_scene as _;

/// 占位探针：确认 crate 已接入 workspace。
pub fn orch_ui_is_alive() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_is_alive() {
        assert!(orch_ui_is_alive());
    }
}
