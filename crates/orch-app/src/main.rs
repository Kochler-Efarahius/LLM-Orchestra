//! orch-app 的 bin 入口：调用 orch-ui 启动 eframe 桌面窗口。

fn main() -> orch_ui::StartupResult {
    orch_ui::run()
}
