//! 五区面板布局：状态栏、时间轴（通栏）、音轨、检查器、舞台。
//!
//! egui 规则：面板按添加顺序摆放，**先加的靠窗口外缘**，`CentralPanel` 必须最后加。
//! 因此顺序是：状态栏（最底）→ 时间轴（通栏，状态栏之上）→ 音轨 → 检查器 → 舞台。
//! 左右面板只到时间轴上缘，与草图 v3 一致。

use std::cell::Cell;

use eframe::egui;
use eframe::egui::{Align2, Color32, FontId, Sense, pos2, vec2};

use crate::app::PanelFlags;
use crate::placeholders as ph;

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
/// 表情图例圆点占位色，与 [`ph::LEGEND_ITEMS`] 一一对应。
const LEGEND_COLORS: [Color32; 5] = [
    Color32::from_rgb(0x8A, 0x8A, 0x8A),
    Color32::from_rgb(0x2E, 0x9E, 0x8F),
    Color32::from_rgb(0xC8, 0x8A, 0x3A),
    Color32::from_rgb(0xB0, 0x4A, 0x3C),
    Color32::from_rgb(0x5B, 0x7F, 0xC0),
];

/// ① 状态栏（窗口最底）：软件显示名、状态、语言、版本。
pub fn status_bar(ui: &mut egui::Ui) {
    egui::Panel::bottom("orch_status_bar")
        .exact_size(26.0)
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.set_min_height(18.0);
                let _ = ui.strong(ph::STATUS_APP_NAME);
                ui.separator();
                ui.label(ph::STATUS_STATE_READY);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(ph::STATUS_VERSION);
                    ui.separator();
                    ui.label(ph::STATUS_LANGUAGE);
                });
            });
        });
}

/// ② 时间轴（通栏，状态栏之上）：左走带控制占位，右小节标尺占位。
pub fn timeline(ui: &mut egui::Ui) {
    egui::Panel::bottom("orch_timeline")
        .resizable(true)
        .default_size(120.0)
        .size_range(80.0..=220.0)
        .show(ui, |ui| {
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let _ = ui.small_button(ph::TL_PLAY);
                let _ = ui.small_button(ph::TL_PAUSE);
                let _ = ui.small_button(ph::TL_AB_LOOP);
                let _ = ui.small_button(ph::TL_SLOW);
                let _ = ui.small_button(ph::TL_STEP);
                ui.separator();
                ui.label(ph::TL_TIME_PLACEHOLDER);
                // 标尺占位吃掉剩余宽度，横贯到窗口右缘。
                let rect = ui.available_rect_before_wrap();
                ui.allocate_rect(rect, Sense::hover());
                draw_ruler(ui, rect);
            });
        });
}

/// 在给定的矩形里画小节标尺占位：左侧文字 + 刻度线与小节号。
fn draw_ruler(ui: &mut egui::Ui, rect: egui::Rect) {
    let painter = ui.painter();
    let stroke = ui.visuals().noninteractive().bg_stroke;
    let text_color = ui.visuals().weak_text_color();

    painter.text(
        pos2(rect.left() + 8.0, rect.center().y),
        Align2::LEFT_CENTER,
        ph::TL_RULER_PLACEHOLDER,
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

/// ③ 音轨（左，320，可拖调宽、可折叠）：工程下拉、空轨列表、底部两按钮。
pub fn left_tracks(ui: &mut egui::Ui, flags: &mut PanelFlags) {
    // 折叠按钮在面板内部，而开合状态由 show_collapsible 独占可变借用，
    // 用 Cell 把「点过折叠」带出来，调用结束后再写回。
    let collapse_clicked = Cell::new(false);
    let mut left_open = flags.left_open;

    egui::Panel::left("orch_tracks_panel")
        .resizable(true)
        .default_size(SIDE_DEFAULT_SIZE)
        .size_range(SIDE_SIZE_RANGE)
        .show_collapsible(ui, &mut left_open, |ui| {
            // 底部按钮组：面板内先加 Panel::bottom 才贴住面板底缘。
            egui::Panel::bottom("orch_tracks_footer").show(ui, |ui| {
                ui.horizontal(|ui| {
                    let _ = ui.button(ph::BTN_RECOGNIZE_INSTRUMENTS);
                    let _ = ui.button(ph::BTN_AUTO_SEATING);
                });
            });

            ui.horizontal(|ui| {
                if ui.small_button(ph::BTN_PANEL_COLLAPSE_LEFT).clicked() {
                    collapse_clicked.set(true);
                }
                egui::ComboBox::from_id_salt("orch_project_combo")
                    .selected_text(ph::PROJECT_NAME_FALLBACK)
                    .show_ui(ui, |ui| {
                        ui.set_min_width(180.0);
                        let _ = ui.selectable_label(true, ph::PROJECT_NAME_FALLBACK);
                    });
                let _ = ui.small_button(ph::MENU_MORE);
            });
            ui.separator();

            ui.horizontal(|ui| {
                let _ = ui.strong(ph::TRACKS_TITLE);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let _ = ui.small_button(ph::TRACKS_ADD);
                });
            });
            ui.label(ph::TRACKS_FILTER_HINT);

            // 空轨示意：M1 只画几条占位行。
            egui::ScrollArea::vertical().show(ui, |ui| {
                for (i, &color) in TRACK_CHIP_COLORS.iter().enumerate() {
                    let n = i + 1;
                    ui.horizontal(|ui| {
                        let (chip, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                        ui.painter().circle_filled(chip.center(), 5.0, color);
                        ui.label(format!("{} {}", ph::TRACK_ROW_NAME, n));
                        ui.label(ph::TRACK_ROW_EMPTY_NOTE);
                    });
                }
            });
        });

    if collapse_clicked.get() {
        left_open = false;
    }
    flags.left_open = left_open;
}

/// ④ 检查器（右，320，与左等宽，可拖调宽、可折叠）：项目 / 乐队 / 场景 / 角色 / 导出。
pub fn right_inspector(ui: &mut egui::Ui, flags: &mut PanelFlags) {
    let collapse_clicked = Cell::new(false);
    let mut right_open = flags.right_open;

    egui::Panel::right("orch_inspector_panel")
        .resizable(true)
        .default_size(SIDE_DEFAULT_SIZE)
        .size_range(SIDE_SIZE_RANGE)
        .show_collapsible(ui, &mut right_open, |ui| {
            ui.horizontal(|ui| {
                if ui.small_button(ph::BTN_PANEL_COLLAPSE_RIGHT).clicked() {
                    collapse_clicked.set(true);
                }
                let _ = ui.strong(ph::INSPECTOR_TITLE);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let _ = ui.small_button(ph::BTN_INSPECTOR_SETTINGS);
                });
            });
            ui.separator();

            egui::ScrollArea::vertical().show(ui, |ui| {
                let sections = [
                    ph::SECTION_PROJECT,
                    ph::SECTION_BAND,
                    ph::SECTION_SCENE,
                    ph::SECTION_ROLES,
                    ph::SECTION_EXPORT,
                ];
                for title in sections {
                    egui::CollapsingHeader::new(title)
                        .default_open(true)
                        .show(ui, |ui| {
                            ui.label(ph::SECTION_PLACEHOLDER_BODY);
                        });
                }
                // 「导出视频」按钮放在导出设置下方（PLAN 第 5 节）。
                let _ = ui.add_sized(
                    [ui.available_width(), 30.0],
                    egui::Button::new(ph::BTN_EXPORT_VIDEO),
                );
            });
        });

    if collapse_clicked.get() {
        right_open = false;
    }
    flags.right_open = right_open;
}

/// ⑤ 舞台（中央）：顶部「编辑席位」开关 + 画面信息，中央预览框，底部表情图例。
pub fn center_stage(ui: &mut egui::Ui, flags: &mut PanelFlags) {
    egui::CentralPanel::default().show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.toggle_value(&mut flags.edit_seats, ph::TOGGLE_EDIT_SEATS);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let _ = ui.small_button(ph::ZOOM_OUT);
                ui.label(ph::ZOOM_LEVEL);
                let _ = ui.small_button(ph::ZOOM_IN);
                ui.label(ph::STAGE_INFO_PLACEHOLDER);
            });
        });
        ui.add_space(8.0);

        // 预览框：本周只是带边框的空区域，M1-03 才在其中渲染舞台。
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
                ph::PREVIEW_PLACEHOLDER,
                FontId::proportional(14.0),
                hint_color,
            );
        });
        ui.add_space(4.0);

        ui.horizontal(|ui| {
            let _ = ui.strong(ph::LEGEND_TITLE);
            ui.separator();
            for (item, color) in ph::LEGEND_ITEMS.iter().zip(LEGEND_COLORS) {
                let (chip, _) = ui.allocate_exact_size(vec2(8.0, 8.0), Sense::hover());
                ui.painter().circle_filled(chip.center(), 4.0, color);
                ui.label(*item);
            }
        });
    });
}
