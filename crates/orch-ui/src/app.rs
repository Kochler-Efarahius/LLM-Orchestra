//! eframe 应用外壳：窗口选项、亮色主题、面板拼装入口。

use eframe::egui;

use crate::layout;

/// 面板开合与界面开关的临时状态（M1-02 只接了开关本身，尚无业务效果）。
pub struct PanelFlags {
    /// 舞台「编辑席位」开关。
    pub edit_seats: bool,
    /// 左面板「音轨」是否展开。
    pub left_open: bool,
    /// 右面板「检查器」是否展开。
    pub right_open: bool,
}

/// 应用外壳：实现 [`eframe::App`]，在根 Ui 上按序拼装五区面板。
pub struct AppShell {
    flags: PanelFlags,
}

impl AppShell {
    /// 由 eframe 的创建上下文构造外壳；在这里显式设定亮色主题。
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        // 库默认是跟随系统（ThemePreference::System），这里显式钉死亮色，
        // 使全局样式落到 egui 的 Visuals::light()，不依赖库默认值。
        cc.egui_ctx.set_theme(egui::Theme::Light);
        Self {
            flags: PanelFlags {
                edit_seats: false,
                left_open: true,
                right_open: true,
            },
        }
    }
}

impl eframe::App for AppShell {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        // 面板添加顺序即摆放顺序（先加的靠外缘）：状态栏最底，时间轴通栏且在其上，
        // 左右面板只到时间轴上缘，舞台吃掉剩余中央区域。
        layout::status_bar(ui);
        layout::timeline(ui);
        layout::left_tracks(ui, &mut self.flags);
        layout::right_inspector(ui, &mut self.flags);
        layout::center_stage(ui, &mut self.flags);
    }
}

/// 启动 eframe 桌面窗口（wgpu 渲染为 eframe 默认 feature，无需显式开启）。
///
/// # Errors
/// 图形上下文初始化失败时原样返回 eframe 的错误。
pub fn run() -> crate::StartupResult {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("LLM's Orchestra") // 窗口标题任意；正式显示名在状态栏。
            .with_inner_size(egui::vec2(1600.0, 900.0))
            .with_min_inner_size(egui::vec2(1280.0, 720.0))
            .with_position(egui::pos2(0.0, 0.0)), // 本机多屏会级联偏移，钉住原点。
        // 注：不用 with_maximized——本机虚拟屏栈上最大化会触发 wgpu 表面与画布
        // 尺寸错位（右下 25% 被裁）。1600×900 超出工作区时由系统钳到工作区。
        ..Default::default()
    };
    eframe::run_native(
        "LLM's Orchestra",
        options,
        Box::new(|cc| Ok(Box::new(AppShell::new(cc)))),
    )
}
