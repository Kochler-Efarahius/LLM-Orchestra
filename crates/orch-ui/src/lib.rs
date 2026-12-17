//! orch-ui：egui 界面；自绘舞台通过 PaintCallback 叠加在同一窗口，
//! 界面文字只写键名，文案经 orch-i18n 解析（M1-02 阶段先集中在 placeholders.rs）。

// 占位引用：把声明的架构依赖边固定进代码，真实实现落地前保持依赖不悬空。
use orch_core as _;
use orch_i18n as _;
use orch_render as _;
use orch_scene as _;

pub mod app;
pub mod layout;
pub mod placeholders;
pub mod tearout;
pub mod viewports;

/// eframe 启动结果别名（供 orch-app 的 bin 入口使用）。
pub type StartupResult = eframe::Result<()>;

/// 启动桌面窗口（M1-02：静态布局骨架）。
pub fn run() -> StartupResult {
    app::run()
}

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
