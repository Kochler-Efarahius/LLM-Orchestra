//! 五区面板布局：顶栏、时间轴（通栏）、音轨、检查器、舞台（M1-08 顶栏化）。
//!
//! egui 规则：面板按添加顺序摆放，**先加的靠窗口外缘**，`CentralPanel` 必须最后加。
//! 因此顺序是：顶栏（最顶）→ 时间轴（通栏，最底）→ 音轨 → 检查器 → 舞台。
//! 左右面板只到时间轴上缘，与草图 v3 一致。
//!
//! 界面文字只写键名（项目硬性约定）：这里的每一处文案都是
//! `t(key)` / `t_with(key, …)`，译文在 `locales/<语言标签>/main.ftl`。
//!
//! 四区标题都是加粗标签，同时充当 tear-out 的拖动手柄（A35）：
//! 按住标签拖出主窗边界即分离为独立子窗口，原区域显示
//! [`detached_placeholder`] 占位（迁移逻辑见 [`crate::tearout`]）。

use std::cell::Cell;

use eframe::egui;
use eframe::egui::{Align2, Color32, FontId, Sense, pos2, vec2};
use orch_i18n::{current_language, language_endonym, t, t_with};

use crate::app::UiState;
use crate::tearout::{DockAction, PanelId};

/// 左右面板的默认宽度（PLAN 第 5 节：左右各 320，与彼此等宽）。
const SIDE_DEFAULT_SIZE: f32 = 320.0;
/// 左右面板可拖调的宽度范围。
const SIDE_SIZE_RANGE: std::ops::RangeInclusive<f32> = 200.0..=480.0;
/// 音轨色标占位色（M1 任意四色，正式色板待设计定稿；彩色只出现在舞台与音轨色标）。
const TRACK_CHIP_COLORS: [Color32; 4] = [
    Color32::from_rgb(0x2E, 0x9E, 0x8F),
    Color32::from_rgb(0xC8, 0x8A, 0x3A),
    Color32::from_rgb(0x5B, 0x7F, 0xC0),
    Color32::from_rgb(0xA5, 0x62, 0xA0),
];
/// 表情图例圆点占位色，与 [`LEGEND_KEYS`] 一一对应。
const LEGEND_COLORS: [Color32; 5] = [
    Color32::from_rgb(0x8A, 0x8A, 0x8A),
    Color32::from_rgb(0x2E, 0x9E, 0x8F),
    Color32::from_rgb(0xC8, 0x8A, 0x3A),
    Color32::from_rgb(0xB0, 0x4A, 0x3C),
    Color32::from_rgb(0x5B, 0x7F, 0xC0),
];
/// 表情图例条目的键名（译文进语言包）。
const LEGEND_KEYS: [&str; 5] = [
    "legend-pp",
    "legend-mf",
    "legend-f",
    "legend-ff",
    "legend-distracted",
];

/// ① 顶栏（窗口最顶）：软件显示名、状态、语言、版本，右端「设置」按钮。
///
/// 状态栏已取消（A34），原状态栏信息上移到这里；按钮点击开关设置子窗口。
pub fn top_bar(ui: &mut egui::Ui, state: &mut UiState) {
    // 折叠按钮同款问题：按钮在闭包内而 settings_open 归 state，
    // 用 Cell 把「点过设置」带出来，调用结束后再写回。
    let settings_clicked = Cell::new(false);

    egui::Panel::top("orch_top_bar")
        .exact_size(34.0)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.set_min_height(24.0);
                let _ = ui.strong(t("app-name"));
                ui.separator();
                ui.label(t("status-ready"));
                ui.separator();
                ui.label(t_with(
                    "status-language",
                    &[("lang", language_endonym(current_language()).into())],
                ));
                ui.label(t_with(
                    "status-version",
                    &[("version", env!("CARGO_PKG_VERSION").into())],
                ));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(t("btn-topbar-settings")).clicked() {
                        settings_clicked.set(true);
                    }
                });
            });
        });

    if settings_clicked.get() {
        state.settings_open = !state.settings_open;
    }
}

/// ② 时间轴（通栏，最底）：左加粗标签（拖动手柄）+ 走带控制占位，右小节标尺占位。
pub fn timeline(ui: &mut egui::Ui, state: &mut UiState) {
    let detached = state.tearout.is_detached(PanelId::Timeline);
    egui::Panel::bottom("orch_timeline")
        .resizable(true)
        .default_size(120.0)
        .size_range(80.0..=220.0)
        .show(ui, |ui| {
            if detached {
                detached_placeholder(ui, PanelId::Timeline, state);
                return;
            }
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                if panel_label(ui, t("timeline-title")).drag_started() {
                    state.drag = Some(PanelId::Timeline);
                }
                ui.separator();
                timeline_transport_and_ruler(ui);
            });
        });
}

/// 时间轴正文（主窗与子窗口共用）：走带控制、时间占位、通栏小节标尺。
fn timeline_transport_and_ruler(ui: &mut egui::Ui) {
    let _ = ui.small_button(t("tl-play"));
    let _ = ui.small_button(t("tl-pause"));
    let _ = ui.small_button(t("tl-ab-loop"));
    let _ = ui.small_button(t("tl-slow"));
    let _ = ui.small_button(t("tl-step"));
    ui.separator();
    ui.label(t("tl-time-placeholder"));
    // 标尺占位吃掉剩余宽度，横贯到窗口右缘。
    let rect = ui.available_rect_before_wrap();
    ui.allocate_rect(rect, Sense::hover());
    draw_ruler(ui, rect);
}

/// 在给定的矩形里画小节标尺占位：左侧文字 + 刻度线与小节号。
fn draw_ruler(ui: &mut egui::Ui, rect: egui::Rect) {
    let painter = ui.painter();
    let stroke = ui.visuals().noninteractive().bg_stroke;
    let text_color = ui.visuals().weak_text_color();

    painter.text(
        pos2(rect.left() + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        t("tl-ruler-placeholder"),
        FontId::proportional(12.0),
        text_color,
    );
    let mut x = rect.left() + 64.0;
    let mut bar = 1;
    while x < rect.right() {
        painter.line_segment(
            [pos2(x, rect.top() + 6.0), pos2(x, rect.bottom() - 6.0)],
            stroke,
        );
        painter.text(
            pos2(x + 2.0, rect.top() + 4.0),
            Align2::LEFT_TOP,
            bar.to_string(),
            FontId::proportional(9.0),
            text_color,
        );
        x += 48.0;
        bar += 1;
    }
}

/// ③ 音轨（左，320，可拖调宽、可折叠）：加粗标签拖手柄、工程下拉、空轨列表、底部两按钮。
pub fn left_tracks(ui: &mut egui::Ui, state: &mut UiState) {
    // 折叠按钮在面板内部，而开合状态由 show_collapsible 独占可变借用，
    // 用 Cell 把「点过折叠」带出来，调用结束后再写回。
    let collapse_clicked = Cell::new(false);
    let mut left_open = state.flags.left_open;
    let detached = state.tearout.is_detached(PanelId::Tracks);

    egui::Panel::left("orch_tracks_panel")
        .resizable(true)
        .default_size(SIDE_DEFAULT_SIZE)
        .size_range(SIDE_SIZE_RANGE)
        .show_collapsible(ui, &mut left_open, |ui| {
            if detached {
                detached_placeholder(ui, PanelId::Tracks, state);
                return;
            }

            // 底部按钮组：面板内先加 Panel::bottom 才贴住面板底缘。
            egui::Panel::bottom("orch_tracks_footer").show(ui, |ui| {
                ui.horizontal(|ui| {
                    let _ = ui.button(t("btn-recognize-instruments"));
                    let _ = ui.button(t("btn-auto-seating"));
                });
            });

            ui.horizontal(|ui| {
                if ui.small_button(t("btn-panel-collapse-left")).clicked() {
                    collapse_clicked.set(true);
                }
                if panel_label(ui, t("tracks-title")).drag_started() {
                    state.drag = Some(PanelId::Tracks);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let _ = ui.small_button(t("tracks-add"));
                });
            });
            ui.separator();

            tracks_project_row(ui);
            ui.separator();
            ui.label(t("tracks-filter-hint"));
            tracks_list_rows(ui);
        });

    if collapse_clicked.get() {
        left_open = false;
    }
    state.flags.left_open = left_open;
}

/// 音轨工程下拉行（主窗与子窗口共用）。
fn tracks_project_row(ui: &mut egui::Ui) {
    egui::ComboBox::from_id_salt("orch_project_combo")
        .selected_text(t("project-name-fallback"))
        .show_ui(ui, |ui| {
            ui.set_min_width(180.0);
            let _ = ui.selectable_label(true, t("project-name-fallback"));
        });
    let _ = ui.small_button(t("menu-more"));
}

/// 音轨空轨列表（主窗与子窗口共用）：M1 只画几条占位行。
fn tracks_list_rows(ui: &mut egui::Ui) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        for (i, &color) in TRACK_CHIP_COLORS.iter().enumerate() {
            let n = i + 1;
            ui.horizontal(|ui| {
                let (chip, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                ui.painter().circle_filled(chip.center(), 5.0, color);
                ui.label(t_with("track-row-name", &[("n", (n as i64).into())]));
                ui.label(t("track-row-empty"));
            });
        }
    });
}

/// ④ 检查器（右，320，与左等宽，可拖调宽、可折叠）：加粗标签拖手柄 + 项目/乐队/场景/角色/导出。
pub fn right_inspector(ui: &mut egui::Ui, state: &mut UiState) {
    let collapse_clicked = Cell::new(false);
    let mut right_open = state.flags.right_open;
    let detached = state.tearout.is_detached(PanelId::Inspector);

    egui::Panel::right("orch_inspector_panel")
        .resizable(true)
        .default_size(SIDE_DEFAULT_SIZE)
        .size_range(SIDE_SIZE_RANGE)
        .show_collapsible(ui, &mut right_open, |ui| {
            if detached {
                detached_placeholder(ui, PanelId::Inspector, state);
                return;
            }

            ui.horizontal(|ui| {
                if ui.small_button(t("btn-panel-collapse-right")).clicked() {
                    collapse_clicked.set(true);
                }
                if panel_label(ui, t("inspector-title")).drag_started() {
                    state.drag = Some(PanelId::Inspector);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let _ = ui.small_button(t("btn-inspector-settings"));
                });
            });
            ui.separator();

            inspector_sections(ui);
        });

    if collapse_clicked.get() {
        right_open = false;
    }
    state.flags.right_open = right_open;
}

/// 检查器分区正文（主窗与子窗口共用）：五个折叠分区 + 导出视频按钮。
fn inspector_sections(ui: &mut egui::Ui) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        for key in [
            "section-project",
            "section-band",
            "section-scene",
            "section-roles",
            "section-export",
        ] {
            egui::CollapsingHeader::new(t(key))
                .default_open(true)
                .show(ui, |ui| {
                    ui.label(t("section-placeholder-body"));
                });
        }
        // 「导出视频」按钮放在导出设置下方（PLAN 第 5 节）。
        let _ = ui.add_sized(
            [ui.available_width(), 30.0],
            egui::Button::new(t("btn-export-video")),
        );
    });
}

/// ⑤ 舞台（中央）：加粗标签拖手柄 + 「编辑席位」开关 + 画面信息，中央预览框，底部表情图例。
pub fn center_stage(ui: &mut egui::Ui, state: &mut UiState) {
    egui::CentralPanel::default().show(ui, |ui| {
        if state.tearout.is_detached(PanelId::Stage) {
            detached_placeholder(ui, PanelId::Stage, state);
            return;
        }

        ui.horizontal(|ui| {
            if panel_label(ui, t("stage-title")).drag_started() {
                state.drag = Some(PanelId::Stage);
            }
            stage_toolbar(ui, state);
        });
        ui.add_space(8.0);
        stage_preview(ui);
        ui.add_space(4.0);
        stage_legend(ui);
    });
}

/// 舞台工具行（主窗与子窗口共用）：「编辑席位」开关 + 缩放/画面信息（右对齐）。
fn stage_toolbar(ui: &mut egui::Ui, state: &mut UiState) {
    ui.toggle_value(&mut state.flags.edit_seats, t("toggle-edit-seats"));
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let _ = ui.small_button(t("zoom-out"));
        ui.label(t("zoom-level"));
        let _ = ui.small_button(t("zoom-in"));
        ui.label(t("stage-info"));
    });
}

/// 舞台预览框（主窗与子窗口共用）：本周只是带边框的空区域，M1-03 起在其中渲染舞台。
fn stage_preview(ui: &mut egui::Ui) {
    // 底部给表情图例留一行高度。
    let legend_height = 24.0;
    let preview_size = vec2(ui.available_width(), ui.available_height() - legend_height);
    let stroke = ui.visuals().noninteractive().bg_stroke;
    let hint_color = ui.visuals().weak_text_color();
    egui::Frame::new().stroke(stroke).show(ui, |ui| {
        let (rect, _) = ui.allocate_exact_size(preview_size, Sense::hover());
        ui.painter().text(
            rect.center(),
            Align2::CENTER_CENTER,
            t("preview-placeholder"),
            FontId::proportional(14.0),
            hint_color,
        );
    });
}

/// 表情图例行（主窗与子窗口共用）。
fn stage_legend(ui: &mut egui::Ui) {
    ui.horizontal(|ui| {
        let _ = ui.strong(t("legend-title"));
        ui.separator();
        for (key, color) in LEGEND_KEYS.iter().zip(LEGEND_COLORS) {
            let (chip, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
            ui.painter().circle_filled(chip.center(), 4.0, color);
            ui.label(t(key));
        }
    });
}

/// 加粗面板标签：既是分区标题，也是 tear-out 的拖动手柄（A35）。
///
/// Heading 级加粗醒目；`click_and_drag` 让 egui 走拖动阈值（~6px），
/// 普通点击不会误触发拖出。悬停显示抓手光标。
fn panel_label(ui: &mut egui::Ui, text: String) -> egui::Response {
    ui.add(
        egui::Label::new(egui::RichText::new(text).strong().heading())
            .sense(egui::Sense::click_and_drag()),
    )
    .on_hover_cursor(egui::CursorIcon::Grab)
}

/// 面板分离后主窗原区域的空占位：「面板已分离」提示 + 「归还」点击回收入口。
fn detached_placeholder(ui: &mut egui::Ui, panel: PanelId, state: &mut UiState) {
    ui.vertical_centered(|ui| {
        ui.add_space(10.0);
        let _ = ui.strong(t("panel-detached-notice"));
        ui.label(t("panel-detached-hint"));
        ui.add_space(6.0);
        if ui.button(t("btn-reembed")).clicked() {
            state.tearout.apply(panel, DockAction::Reembed);
        }
    });
}

/// 子窗口里某个已分离面板的正文（标题行由 [`crate::viewports`] 负责）。
pub fn panel_body(ui: &mut egui::Ui, panel: PanelId, state: &mut UiState) {
    match panel {
        PanelId::Tracks => {
            tracks_project_row(ui);
            ui.separator();
            ui.label(t("tracks-filter-hint"));
            tracks_list_rows(ui);
            ui.separator();
            ui.horizontal(|ui| {
                let _ = ui.button(t("btn-recognize-instruments"));
                let _ = ui.button(t("btn-auto-seating"));
            });
        }
        PanelId::Inspector => {
            inspector_sections(ui);
        }
        PanelId::Stage => {
            ui.horizontal(|ui| stage_toolbar(ui, state));
            ui.add_space(8.0);
            stage_preview(ui);
            ui.add_space(4.0);
            stage_legend(ui);
        }
        PanelId::Timeline => {
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                timeline_transport_and_ruler(ui);
            });
        }
    }
}
