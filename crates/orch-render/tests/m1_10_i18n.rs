//! M1-10 headless 验收：Fluent 多语言接入——切换语言后界面文字变化（决策 A33）。
//!
//! kittest 无窗口跑 [`orch_ui::app::AppShell`]：默认简中整帧快照，切到英文后
//! 顶栏按钮与面板标题随语言变化，两份产物出 `local/shots/`。设置窗是
//! deferred viewport，kittest 只建根视口的控件树，所以语言切换直接走
//! [`orch_i18n::set_language`]（设置窗单选列表逻辑由 orch-i18n 单测覆盖）。

use std::path::PathBuf;

use eframe::egui;
use egui_kittest::kittest::Queryable;

/// 产物目录：workspace 根下的 local/shots（local/ 已 gitignore，不进仓库）。
fn shots_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../local/shots")
}

/// 给 harness 的 Context 挂一枚系统中文黑体作 fallback：egui 自带字体只有
/// Ubuntu-Light，而界面默认文案是简体中文，kittest 默认缺字形即 panic。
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

/// 切换语言后界面文字变化：简中默认 → 英文按钮/标题 → 恢复简中，双语各出一张快照。
#[test]
fn language_switch_changes_ui_text_and_snapshots() {
    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1600.0, 900.0))
        .with_context_setup(install_cjk_fonts)
        // 音轨的工程下拉 ComboBox 尚无 accessible name，属既有产物（M1-07 同款
        // 处理）；本任务不重构 UI，等后续 UI 任务补名后再开这项检查。
        .with_accessibility_check(false)
        .build_eframe(|cc| orch_ui::app::AppShell::new(cc));

    // kittest 构造时会用自己的默认主题覆盖 AppShell::new 钉死的亮色，
    // 这里改回亮色再跑一帧，让快照反映桌面 eframe 的真实观感（M1-02 决定）。
    harness.ctx.set_theme(egui::Theme::Light);
    harness.run();

    // 默认简中：顶栏按钮是「设置」，英文文案不应出现。
    assert!(
        harness.query_by_label("设置").is_some(),
        "默认语言应为简中：控件树里找不到「设置」"
    );
    assert!(
        harness.query_by_label("Settings").is_none(),
        "默认语言不应出现英文「Settings」"
    );

    let img = harness.render().expect("kittest 无窗口渲染失败");
    let path = shots_dir().join("m1-10_ui_zh-Hans.png");
    orch_render::save_png_rgba8(&path, img.width(), img.height(), &img.into_raw())
        .expect("写出简中快照 PNG");

    // 切英文 → 同一棵控件树上按钮与面板标题变英文。
    assert!(orch_i18n::set_language("en"));
    harness.step(); // 至少跑一帧让新语言生效
    harness.run();

    assert!(
        harness.query_by_label("Settings").is_some(),
        "切换英文后顶栏应有「Settings」"
    );
    assert!(
        harness.query_by_label("设置").is_none(),
        "切换英文后不应再有「设置」"
    );
    assert!(
        harness.query_by_label("Tracks").is_some(),
        "切换英文后左面板标题应为「Tracks」"
    );
    assert!(
        harness.query_by_label("音轨").is_none(),
        "切换英文后不应再有「音轨」"
    );

    let img = harness.render().expect("kittest 无窗口渲染失败");
    let path = shots_dir().join("m1-10_ui_en.png");
    orch_render::save_png_rgba8(&path, img.width(), img.height(), &img.into_raw())
        .expect("写出英文快照 PNG");

    // 恢复默认语言，不把全局状态留在英文。
    assert!(orch_i18n::set_language(orch_i18n::DEFAULT_LANGUAGE));
}
