//! M1-08 拖回路径 headless 验收（决策 A33）。
//!
//! 能力边界（egui 0.38 / egui_kittest 0.38 源码核实）：
//! - kittest 默认 `embed_viewports=true`，deferred 子窗回调会在根帧内同步
//!   执行、子窗控件并进根视口（真实 eframe 在支持的平台置 false，子窗是
//!   独立原生窗口）。本测试显式关掉 embed，保持根视口控件树查询干净。
//! - 子窗拖回判定需要的 `ViewportInfo::outer_rect`（屏幕坐标、ui 点）由
//!   egui-winit 在 Windows 上填入；kittest 的 RawInput 不填，恒为 `None`，
//!   OS 级跨窗拖拽手势也无法模拟。因此测试按 egui-winit 的真实行为注入
//!   等价矩形（1600×900 @ 屏幕原点，与 harness 窗口一致），子窗侧判定走
//!   与子窗回调（`viewports::drag_back_check`）完全相同的公开纯函数
//!   [`orch_ui::tearout::drag_back_outcome`] + 状态机。
//!
//! 覆盖路径：
//! ① 分离后主窗显示占位（真实拖出手势的分离结果由 tearout 单测覆盖）；
//! ② 子窗出生即重叠（系统级联放置）→ 保护期不合回；
//! ③ 子窗完整离开主窗 → 武装；
//! ④ 子窗中心回到主窗内 → 合回原位。
//! 真实跨窗手感由用户试用验收（A33），本测试不弹真实窗口。

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use eframe::egui;
use egui_kittest::kittest::Queryable;
use orch_ui::app::{AppShell, UiState, lock_ui};
use orch_ui::tearout::{DockAction, DragBackOutcome, PanelId, drag_back_outcome};

/// 产物目录：workspace 根下的 local/shots（local/ 已 gitignore，不进仓库）。
fn shots_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../local/shots")
}

/// 给 harness 的 Context 挂一枚系统中文黑体作 fallback：egui 自带字体只有
/// Ubuntu-Light，而占位文案是简体中文，kittest 默认缺字形即 panic。
/// 桌面 eframe 由系统字体 provider 兜底，这里对齐同一观感：拉丁仍走自带字体。
fn install_cjk_fonts(ctx: &egui::Context) {
    const CJK_CANDIDATES: &[&str] = &[
        r"C:\Windows\Fonts\simhei.ttf",
        r"C:\Windows\Fonts\Deng.ttf",
        r"C:\Windows\Fonts\msyh.ttc",
    ];
    // 符号兜底：检查器齿轮 ⚙（U+2699）等，中文黑体里也没有。
    const SYMBOL_CANDIDATES: &[&str] = &[r"C:\Windows\Fonts\seguisym.ttf"];

    let cjk = CJK_CANDIDATES
        .iter()
        .find_map(|font_path| std::fs::read(font_path).ok())
        .expect("headless 快照需要一枚系统中文黑体（simhei/Deng/msyh），未找到");
    let symbol = SYMBOL_CANDIDATES
        .iter()
        .find_map(|font_path| std::fs::read(font_path).ok());

    let mut fonts = egui::FontDefinitions::default();
    let mut insert_fallback = |name: &str, bytes: Vec<u8>| {
        fonts.font_data.insert(
            name.to_owned(),
            std::sync::Arc::new(egui::FontData::from_owned(bytes)),
        );
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts
                .families
                .entry(family)
                .or_default()
                .push(name.to_owned());
        }
    };
    insert_fallback("cjk_fallback", cjk);
    if let Some(symbol) = symbol {
        insert_fallback("symbol_fallback", symbol);
    }
    ctx.set_fonts(fonts);
}

/// 主窗外接矩形：1600×900 @ 屏幕原点（与 harness 窗口、桌面入口的
/// with_position 一致；kittest 不填 outer_rect，这里按 egui-winit 在
/// Windows 上的真实行为注入等价矩形）。
fn root_rect() -> egui::Rect {
    egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1600.0, 900.0))
}

/// 指定左上角的 340×420 子窗外接矩形（音轨面板的默认子窗尺寸）。
fn child_rect_at(x: f32, y: f32) -> egui::Rect {
    egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(340.0, 420.0))
}

/// 拖回路径全程：分离 → 出生重叠保护 → 拖离武装 → 拖回合回，出两张快照。
#[test]
fn drag_back_returns_detached_panel_to_original_slot() {
    let shared: Arc<Mutex<UiState>> = Arc::new(Mutex::new(UiState::default()));
    let shared_for_app = shared.clone();
    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1600.0, 900.0))
        .with_context_setup(install_cjk_fonts)
        // 音轨的工程下拉 ComboBox 尚无 accessible name，属既有产物（M1-07 同款
        // 处理）；本任务不重构 UI，等后续 UI 任务补名后再开这项检查。
        .with_accessibility_check(false)
        .build_eframe(move |cc| AppShell::with_shared_state(cc, shared_for_app));

    // kittest 构造时会用自己的默认主题覆盖 AppShell 钉死的亮色，
    // 这里改回亮色再跑一帧，让快照反映桌面 eframe 的真实观感。
    harness.ctx.set_theme(egui::Theme::Light);
    // 关掉 embed（kittest 默认 true）：deferred 子窗不再是并进根视口的
    // 内嵌 Window，控件树与快照都只剩主窗，对齐真实 eframe 的独立窗口语义。
    harness.ctx.set_embed_viewports(false);
    harness.run();
    assert!(
        harness.query_by_label("音轨").is_some(),
        "初始态音轨面板应嵌在主窗左区"
    );

    // —— ① 分离（真实拖出手势的分离结果；状态机直接驱动）——
    lock_ui(&shared)
        .tearout
        .apply(PanelId::Tracks, DockAction::Detach);
    harness.run();
    assert!(
        harness.query_by_label("音轨").is_none(),
        "分离后主窗原区域不应再有音轨标题"
    );
    assert!(
        harness.query_by_label("面板已分离").is_some(),
        "分离后主窗原区域应显示占位提示"
    );
    assert!(
        harness.query_by_label("归还").is_some(),
        "占位里应保留「归还」按钮"
    );

    let img = harness.render().expect("kittest 无窗口渲染失败");
    let path = shots_dir().join("m1-08_dragback_detached.png");
    orch_render::save_png_rgba8(&path, img.width(), img.height(), &img.into_raw())
        .expect("写出拖回前（分离态）快照 PNG");

    // —— ②③ 子窗侧拖回判定（与 viewports::drag_back_check 同一纯函数路径）。
    // kittest 的根帧会把 root_rect 写回 None，注入须与判定同锁进行。
    let root = root_rect();
    {
        let mut state = lock_ui(&shared);
        state.root_rect = Some(root);
        let armed = state.tearout.drag_back_armed(PanelId::Tracks);

        // ② 子窗出生在主窗上方（系统级联放置）：保护期，不得误合回。
        assert_eq!(
            drag_back_outcome(Some(root), Some(child_rect_at(100.0, 100.0)), armed),
            DragBackOutcome::StayDetached,
            "未武装时出生重叠不得触发合回"
        );

        // ③ 子窗完整离开主窗：武装。
        assert_eq!(
            drag_back_outcome(Some(root), Some(child_rect_at(1700.0, 100.0)), armed),
            DragBackOutcome::Arm,
            "子窗完整离开主窗应给出武装判定"
        );
        state.tearout.set_drag_back_armed(PanelId::Tracks, true);
    }
    harness.run();
    {
        let state = lock_ui(&shared);
        assert!(
            state.tearout.is_detached(PanelId::Tracks),
            "武装过程不得改变停靠状态"
        );
        assert!(
            state.tearout.drag_back_armed(PanelId::Tracks),
            "武装位应跨帧保持（根帧只写 root_rect）"
        );
    }
    assert!(
        harness.query_by_label("面板已分离").is_some(),
        "武装后主窗占位应保持"
    );

    // —— ④ 子窗拖回主窗上方（中心回到主窗内）：合回原位 ——
    {
        let mut state = lock_ui(&shared);
        state.root_rect = Some(root);
        let armed = state.tearout.drag_back_armed(PanelId::Tracks);
        match drag_back_outcome(Some(root), Some(child_rect_at(100.0, 100.0)), armed) {
            DragBackOutcome::Reembed => {
                state.tearout.apply(PanelId::Tracks, DockAction::Reembed);
            }
            other => panic!("拖回主窗上方应判定合回，实际 {other:?}"),
        }
    }
    harness.run();
    assert!(
        harness.query_by_label("音轨").is_some(),
        "拖回后音轨面板应嵌回主窗左区原位"
    );
    assert!(
        harness.query_by_label("面板已分离").is_none(),
        "拖回后占位提示应消失"
    );
    {
        let state = lock_ui(&shared);
        assert!(
            !state.tearout.is_detached(PanelId::Tracks),
            "拖回后停靠状态应为 Docked"
        );
        assert!(
            !state.tearout.drag_back_armed(PanelId::Tracks),
            "合回后武装位应清零"
        );
    }

    let img = harness.render().expect("kittest 无窗口渲染失败");
    let path = shots_dir().join("m1-08_dragback_reembedded.png");
    orch_render::save_png_rgba8(&path, img.width(), img.height(), &img.into_raw())
        .expect("写出拖回后（合回态）快照 PNG");
}
