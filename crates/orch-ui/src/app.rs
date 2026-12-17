//! eframe 应用外壳：窗口选项、亮色主题、顶栏五区拼装、tear-out 子窗口派发。

use std::sync::{Arc, Mutex, MutexGuard};

use eframe::egui;

use crate::fonts;
use crate::layout;
use crate::tearout::{DockAction, DragOutcome, PanelId};
use crate::viewports;

/// 面板开合与界面开关的临时状态（M1-02 只接了开关本身，尚无业务效果）。
pub struct PanelFlags {
    /// 舞台「编辑席位」开关。
    pub edit_seats: bool,
    /// 左面板「音轨」是否展开。
    pub left_open: bool,
    /// 右面板「检查器」是否展开。
    pub right_open: bool,
}

/// 主窗与全部子窗口共享的界面状态。
///
/// deferred viewport 的回调要求 `Send + Sync + 'static`，不能借用 AppShell
/// 的字段，所以整份状态放进 `Arc<Mutex<UiState>>`，主窗与子窗口读写同一份。
pub struct UiState {
    /// 面板开合等开关。
    pub flags: PanelFlags,
    /// 四面板嵌/分离停靠状态（纯函数状态机见 [`crate::tearout`]）。
    pub tearout: crate::tearout::TearoutState,
    /// 设置子窗口是否开着。
    pub settings_open: bool,
    /// 正被拖动标签的面板（拖动中暂存；指针出主窗即分离）。
    pub drag: Option<PanelId>,
    /// 主窗外接矩形（屏幕坐标、ui 点，来自 `ViewportInfo::outer_rect`）。
    ///
    /// 主窗每帧写入；子窗回调据此做拖回判定（见
    /// [`crate::tearout::drag_back_outcome`]）。`None` = 位置未知
    /// （Wayland、kittest 等），此时拖回永不触发（安全缺省）。
    pub root_rect: Option<egui::Rect>,
}

impl Default for UiState {
    fn default() -> Self {
        Self {
            flags: PanelFlags {
                edit_seats: false,
                left_open: true,
                right_open: true,
            },
            tearout: crate::tearout::TearoutState::default(),
            settings_open: false,
            drag: None,
            root_rect: None,
        }
    }
}

/// 锁住共享 UI 状态；Mutex 中毒时恢复数据继续跑，避免一次 panic 连坐全部窗口。
pub fn lock_ui(state: &Mutex<UiState>) -> MutexGuard<'_, UiState> {
    state
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// 应用外壳：实现 [`eframe::App`]，在根 Ui 上按序拼装顶栏与五区面板，
/// 并为设置窗 / 已分离面板派发原生子窗口。
pub struct AppShell {
    /// 主窗与子窗口共享状态（deferred 回调经由 Arc 读写）。
    state: Arc<Mutex<UiState>>,
}

impl AppShell {
    /// 由 eframe 的创建上下文构造外壳；在这里显式设定亮色主题。
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        Self::with_shared_state(cc, Arc::new(Mutex::new(UiState::default())))
    }

    /// 以给定共享状态构造外壳（headless 验收注入点）。
    ///
    /// egui_kittest 只建根视口控件树且拿不到内部 app，测试无法从 harness
    /// 侧触达 [`AppShell`] 的私有状态；验收拖回路径（A33）时先自建
    /// `Arc<Mutex<UiState>>`，从这里注入并保留句柄逐帧驱动。桌面入口
    /// [`AppShell::new`] 不受影响。
    pub fn with_shared_state(cc: &eframe::CreationContext<'_>, state: Arc<Mutex<UiState>>) -> Self {
        // 库默认是跟随系统（ThemePreference::System），这里显式钉死亮色，
        // 使全局样式落到 egui 的 Visuals::light()，不依赖库默认值。
        // ThemePreference::Light 一经设定，egui 对 RawInput::system_theme
        // （系统暗色）不再理会，真机窗口内容与标题栏都不会随系统翻暗。
        cc.egui_ctx.set_theme(egui::Theme::Light);
        // 18 语言字形兜底（中文/韩文/日文/拉丁扩展/符号）；快照测试走同一
        // 入口（见 [`crate::fonts`]），保证快照观感与真机一致。
        fonts::install(&cc.egui_ctx);
        // M1-03：把舞台 wgpu 管线装进 egui-wgpu 渲染器。窗口路由 eframe 注入
        // RenderState；kittest 无窗口路同样经 CreationContext 注入，所以这里是
        // 窗口预览与 headless 快照共同的初始化点（绘制本体见 orch-render::stage）。
        if let Some(render_state) = &cc.wgpu_render_state {
            orch_render::stage::install_stage_resources(
                &render_state.device,
                render_state.target_format,
                &mut render_state.renderer.write(),
            );
        }
        Self { state }
    }

    /// 拖出判定（A35）：拖着的标签一旦把指针带出主窗矩形即分离。
    ///
    /// 判定逻辑纯函数化在 [`crate::tearout::drag_outcome`]，这里只做接线。
    fn handle_drag(ctx: &egui::Context, state: &mut UiState) {
        let Some(panel) = state.drag else {
            return;
        };
        let (primary_down, latest_pos, viewport_rect) = ctx.input(|i| {
            (
                i.pointer.primary_down(),
                i.pointer.latest_pos(),
                i.viewport_rect(),
            )
        });
        match crate::tearout::drag_outcome(viewport_rect, primary_down, latest_pos) {
            DragOutcome::KeepDragging => {}
            DragOutcome::Cancel => state.drag = None,
            DragOutcome::Detach => {
                state.tearout.apply(panel, DockAction::Detach);
                state.drag = None;
            }
        }
    }
}

impl eframe::App for AppShell {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();

        // —— 主窗布局 ——
        // 面板添加顺序即摆放顺序（先加的靠外缘）：顶栏最顶，时间轴通栏且在最底，
        // 左右面板只到时间轴上缘，舞台吃掉剩余中央区域。
        {
            let mut state = lock_ui(&self.state);
            // 主窗矩形每帧写入共享状态，供子窗拖回判定（位置吸附）。
            state.root_rect = ctx.input(|i| i.viewport().outer_rect);
            Self::handle_drag(&ctx, &mut state);
            layout::top_bar(ui, &mut state);
            layout::timeline(ui, &mut state);
            layout::left_tracks(ui, &mut state);
            layout::right_inspector(ui, &mut state);
            layout::center_stage(ui, &mut state);
        }

        // —— 子窗口派发 ——
        // show_viewport_deferred 只是注册回调（稍后才执行），但稳妥起见先读出
        // 该开哪些窗口、放下锁，再注册；子回调内部各自短暂上锁。
        let (settings_open, detached) = {
            let state = lock_ui(&self.state);
            (
                state.settings_open,
                state.tearout.detached().collect::<Vec<_>>(),
            )
        };
        if settings_open {
            viewports::show_settings(&ctx, &self.state);
        }
        for panel in detached {
            viewports::show_detached_panel(&ctx, panel, &self.state);
        }
    }
}

/// 启动 eframe 桌面窗口（wgpu 渲染为 eframe 默认 feature，无需显式开启）。
///
/// 亮色钉死说明（M1 设置窗修复核实 eframe 0.38.1 源码）：本版 `NativeOptions`
/// 已没有 `follow_system_theme` / `default_theme` 字段，跟随系统与否由
/// egui 的 `ThemePreference` 决定——默认 `System` 会吃 `RawInput::system_theme`
/// （Windows 暗色会翻暗）。钉死动作在 App 创建闭包里完成：
/// [`AppShell::new`] → [`AppShell::with_shared_state`] 里
/// `ctx.set_theme(Theme::Light)`，即 `ThemePreference::Light`，此后系统主题
/// 变化只更新输入不改变样式；egui 还会依该偏好对原生窗口下发
/// `ViewportCommand::SetTheme(Light)`，标题栏同样保持亮色。子窗口共用同一
/// Context，一并生效。`ViewportBuilder` 在本版没有主题相关项。
///
/// # Errors
/// 图形上下文初始化失败时原样返回 eframe 的错误。
pub fn run() -> crate::StartupResult {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            // 窗口标题 = 语言包里的软件显示名（键 app-name，随界面语言变化）。
            .with_title(orch_i18n::t("app-name"))
            .with_inner_size(egui::vec2(1600.0, 900.0))
            .with_min_inner_size(egui::vec2(1280.0, 720.0))
            .with_position(egui::pos2(0.0, 0.0)), // 本机多屏会级联偏移，钉住原点。
        // 注：不用 with_maximized——本机虚拟屏栈上最大化会触发 wgpu 表面与画布
        // 尺寸错位（右下 25% 被裁）。1600×900 超出工作区时由系统钳到工作区。
        ..Default::default()
    };
    eframe::run_native(
        // eframe 的内部应用标识（持久化键），保持固定英文，不随界面语言漂移。
        "LLM's Orchestra",
        options,
        Box::new(|cc| Ok(Box::new(AppShell::new(cc)))),
    )
}
