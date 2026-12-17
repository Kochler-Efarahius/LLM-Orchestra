//! 独立原生子窗口（egui viewport，M1-08 / A35）：设置窗口与 tear-out 面板窗口。
//!
//! 全部用 `show_viewport_deferred`：回调要求 `Send + Sync + 'static`，
//! 因此界面状态放在 `Arc<Mutex<UiState>>`（见 [`crate::app`]）里共享，
//! 主窗与子窗口读写同一份。非模态、非标签页；主窗每帧对应该存在的子窗口
//! 调用一次 show，不再调用即关闭（回收 / 设置关闭都走这条路）。
//! 子窗拖回主窗（位置吸附，见 [`crate::tearout::drag_back_outcome`]）
//! 也由子窗回调自行判定后回收。

use std::sync::{Arc, Mutex};

use eframe::egui;
use orch_i18n::{LANGUAGES, current_language, set_language, t};

use crate::app::{UiState, lock_ui};
use crate::layout;
use crate::tearout::{DockAction, DragBackOutcome, PanelId};

/// 设置子窗口的 viewport id（主窗是 ROOT，与其区分开）。
fn settings_viewport_id() -> egui::ViewportId {
    // Id::unique 按来源哈希，同一字符串每帧得到同一 id（viewport id 必须跨帧稳定）。
    egui::ViewportId(egui::Id::unique("orch_settings_vp"))
}

/// 打开/保持设置子窗口（非模态、可重复开关；每帧由主窗调用）。
///
/// 关闭路径有三条：顶栏按钮再点一次、窗口内「关闭」按钮、窗口 ✕
/// （子回调里检测 `close_requested`，把共享的 settings_open 置回 false，
/// 主窗下一帧就不再 show，窗口随之关闭；不影响主窗）。
pub fn show_settings(ctx: &egui::Context, shared: &Arc<Mutex<UiState>>) {
    let shared = shared.clone();
    ctx.show_viewport_deferred(
        settings_viewport_id(),
        egui::ViewportBuilder::default()
            .with_title(t("settings-title"))
            // 18 种语言的单选列表需要纵向空间（比 M1-08 的 280 高）。
            .with_inner_size(egui::vec2(360.0, 460.0))
            .with_resizable(true),
        move |ui, _class| {
            let mut state = lock_ui(&shared);
            if ui.ctx().input(|i| i.viewport().close_requested()) {
                state.settings_open = false;
                return;
            }
            settings_body(ui, &mut state);
        },
    );
}

/// 设置窗口正文（M1-10：语言即时切换已接通；主题仍是静态占位，M6 实装）。
fn settings_body(ui: &mut egui::Ui, state: &mut UiState) {
    let _ = ui.add(egui::Label::new(
        egui::RichText::new(t("settings-title")).strong().heading(),
    ));
    ui.separator();

    // 语言分区：18 种语言单选，条目用各自的自称名（endonym），即时生效。
    let _ = ui.strong(t("settings-section-language"));
    let current = current_language();
    egui::ScrollArea::vertical()
        .max_height(180.0)
        .show(ui, |ui| {
            for info in LANGUAGES {
                if ui.radio(info.code == current, info.endonym).clicked() {
                    set_language(info.code);
                }
            }
        });
    ui.add_space(8.0);

    let _ = ui.strong(t("settings-section-theme"));
    let _ = ui.radio(true, t("settings-theme-light"));
    let _ = ui.radio(false, t("settings-theme-dark"));
    ui.add_space(12.0);

    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        if ui.button(t("settings-btn-close")).clicked() {
            state.settings_open = false;
        }
    });
}

/// 打开/保持某个已分离面板的原生子窗口（每帧由主窗对每个 detached 面板调用）。
///
/// 子窗口头部显示同一枚加粗标签 + 「归还」按钮；点「归还」、点窗口 ✕、
/// 或把子窗拖回主窗上方（位置吸附判定，见 [`drag_back_check`]）
/// 都走 [`DockAction::Reembed`]，主窗原区域的占位随之变回面板本体。
pub fn show_detached_panel(ctx: &egui::Context, panel: PanelId, shared: &Arc<Mutex<UiState>>) {
    let shared = shared.clone();
    let builder = egui::ViewportBuilder::default()
        .with_title(panel.title())
        .with_inner_size(panel.default_window_size())
        .with_resizable(true);
    ctx.show_viewport_deferred(panel.viewport_id(), builder, move |ui, _class| {
        let mut state = lock_ui(&shared);
        if ui.ctx().input(|i| i.viewport().close_requested()) {
            // 用户点子窗口的 ✕：直接回收嵌回主窗原位。
            state.tearout.apply(panel, DockAction::Reembed);
            return;
        }
        if drag_back_check(ui, panel, &mut state) {
            return;
        }

        // 头部：同一枚加粗标签（标题用途）+ 「归还」按钮。
        ui.horizontal(|ui| {
            let _ = ui.add(egui::Label::new(
                egui::RichText::new(panel.title()).strong().heading(),
            ));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(t("btn-reembed")).clicked() {
                    state.tearout.apply(panel, DockAction::Reembed);
                }
            });
        });
        ui.separator();
        layout::panel_body(ui, panel, &mut state);
    });
}

/// 拖回判定（每帧，在子窗回调里执行）。
///
/// 子窗拿自己的 `ViewportInfo::outer_rect`（屏幕坐标、ui 点；Windows 可用），
/// 与主窗每帧写入共享状态的 [`UiState::root_rect`] 走纯函数
/// [`crate::tearout::drag_back_outcome`]：子窗完整离开主窗一次（武装）后，
/// 中心回到主窗矩形内即回收合回，主窗下一帧不再 show 本子窗，窗口随之
/// 关闭、面板回到原位。矩形未知时（Wayland、kittest）永不触发。
///
/// 返回是否已回收（调用方应立即返回，不再绘制正文）。
fn drag_back_check(ui: &egui::Ui, panel: PanelId, state: &mut UiState) -> bool {
    let child_rect = ui.ctx().input(|i| i.viewport().outer_rect);
    match crate::tearout::drag_back_outcome(
        state.root_rect,
        child_rect,
        state.tearout.drag_back_armed(panel),
    ) {
        DragBackOutcome::StayDetached => false,
        DragBackOutcome::Arm => {
            state.tearout.set_drag_back_armed(panel, true);
            false
        }
        DragBackOutcome::Reembed => {
            state.tearout.apply(panel, DockAction::Reembed);
            // 主动请求重绘，让主窗尽快收敛占位变回面板本体。
            ui.ctx().request_repaint();
            true
        }
    }
}
