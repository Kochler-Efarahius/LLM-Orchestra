//! 设置子窗口修复验收（headless，不弹真实窗口）：设置窗打开状态出 PNG 到
//! `local/shots/`，验证三件事——
//! ① 无任何键名字面量：`t()` 缺键会原样返回键名画上界面（曾渲染出字面量
//!    settings-section-theme），这里对设置窗用到的全部键逐一反查控件树；
//! ② 主题分区与语言列表文案齐全：主题（占位，M6 实装）+ 18 种语言自称名
//!    全部命中控件树，高风险字形（한국어 / 日本語 / Tiếng Việt /
//!    Українська 等）用 ScrollIntoView 滚入可视区分拍；
//! ③ 整体白底黑字（亮色主题）：浅底占大头 + 深色文字像素足够多。
//!
//! 字体走产品同款 [`orch_ui::fonts::install`]（kittest 缺字形即 panic，
//! 兜底必须先挂）；嵌入视口（kittest 默认 embed_viewports=true）下设置窗
//! 控件并入根视口控件树，ScrollArea 不剔除视区外控件，逐项可查。

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use eframe::egui;
use egui_kittest::kittest::Queryable;
use orch_ui::app::{AppShell, UiState, lock_ui};

/// 产物目录：workspace 根下的 local/shots（local/ 已 gitignore，不进仓库）。
fn shots_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../local/shots")
}

/// 粗像素检查：把整帧 RGBA8 扫一遍，返回（亮像素数、暗像素数）。
/// 亮 = 红通道 > 150；暗 = 三通道都 < 80。只看 alpha=255 的不透明像素。
fn count_bright_and_dark(rgba: &[u8]) -> (usize, usize) {
    let mut bright = 0usize;
    let mut dark = 0usize;
    for px in rgba.as_chunks::<4>().0 {
        let (r, g, b, a) = (px[0], px[1], px[2], px[3]);
        if a != 255 {
            continue;
        }
        if r > 150 {
            bright += 1;
        }
        if r < 80 && g < 80 && b < 80 {
            dark += 1;
        }
    }
    (bright, dark)
}

/// 设置窗正文引用的全部键名（viewports::settings_body 逐条对齐）；
/// 缺键时这些字面量会被画上界面，逐一反查控件树应为「不存在」。
const SETTINGS_KEYS: &[&str] = &[
    "settings-title",
    "settings-section-language",
    "settings-section-theme",
    "settings-theme-light",
    "settings-theme-dark",
    "settings-btn-close",
];

/// 18 种语言自称名（与 orch_i18n::LANGUAGES 顺序一致；顺序即列表展示序）。
const ENDONYMS: &[&str] = &[
    "简体中文",
    "繁體中文",
    "English",
    "Русский",
    "Français",
    "Deutsch",
    "Português",
    "Español",
    "日本語",
    "한국어",
    "Bahasa Indonesia",
    "Tiếng Việt",
    "Türkçe",
    "Polski",
    "Italiano",
    "Українська",
    "Română",
    "Nederlands",
];

/// 设置窗打开态整帧验收：无键名字面量 + 18 自称名齐全 + 白底黑字，分拍出 PNG。
#[test]
fn settings_window_renders_translations_and_all_languages() {
    let shared: Arc<Mutex<UiState>> = Arc::new(Mutex::new(UiState::default()));
    lock_ui(&shared).settings_open = true;
    let shared_for_app = shared.clone();
    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1600.0, 900.0))
        // 字体与产品 App 初始化走同一入口（orch_ui::fonts）：18 语言字形
        // 兜底，保证快照字形与真机一致。kittest 缺字形即 panic，兜底必须先挂。
        .with_context_setup(orch_ui::fonts::install)
        // 音轨的工程下拉 ComboBox 尚无 accessible name，属既有产物（M1-07 同款
        // 处理）；本任务不重构 UI，等后续 UI 任务补名后再开这项检查。
        .with_accessibility_check(false)
        .build_eframe(move |cc| AppShell::with_shared_state(cc, shared_for_app));

    // kittest 构造时会用自己的默认主题覆盖 AppShell 钉死的亮色，
    // 这里改回亮色再跑一帧，让快照反映桌面 eframe 的真实观感。
    harness.ctx.set_theme(egui::Theme::Light);
    harness.run();

    // —— (a) 无键名字面量：设置窗每个键反查控件树，都应不存在 ——
    // （用 query_all：如「设置」同时命中窗口标题栏与正文标题，query 单命中会 panic）
    for literal in SETTINGS_KEYS {
        assert!(
            harness.query_all_by_label(literal).next().is_none(),
            "键名 {literal:?} 泄漏到了设置窗上（语言包缺键？）"
        );
    }
    // 标题与主题分区文案应正常出现（主题单选是静态占位，M6 实装，不算缺键）。
    assert!(
        !harness.query_all_by_label("设置").next().is_none(),
        "设置窗标题缺失"
    );
    assert!(
        !harness.query_all_by_label("主题").next().is_none(),
        "主题分区标题缺失"
    );
    assert!(
        !harness.query_all_by_label("亮色").next().is_none(),
        "亮色单选缺失"
    );
    assert!(
        !harness.query_all_by_label("暗色").next().is_none(),
        "暗色单选缺失"
    );
    assert!(
        !harness.query_all_by_label("关闭").next().is_none(),
        "关闭按钮缺失"
    );

    // —— (b) 18 种语言自称名全部命中控件树 ——
    for endonym in ENDONYMS {
        assert!(
            !harness.query_all_by_label(endonym).next().is_none(),
            "语言列表缺自称名 {endonym:?}（字形或键问题）"
        );
    }

    // 快照像素检查（在分拍前对最终帧做；渲染后再断言，失败也留产物）。
    fn check_light_theme(rgba: &[u8], tag: &str) {
        let (bright, dark) = count_bright_and_dark(rgba);
        let total = rgba.len() / 4;
        assert!(
            bright * 2 > total,
            "{tag}: 不是白底（亮像素 {bright} / {total}）"
        );
        assert!(dark > 1_000, "{tag}: 没有可辨认的黑字（暗像素 {dark}）");
    }

    // 分拍滚动：ScrollArea 默认只露出前约 8 项，把高风险自称名滚入可视区。
    let shot = |harness: &mut egui_kittest::Harness<orch_ui::app::AppShell>, name: &str| {
        let img = harness.render().expect("kittest 无窗口渲染失败");
        check_light_theme(img.as_raw(), name);
        let path = shots_dir().join(name);
        orch_render::save_png_rgba8(&path, img.width(), img.height(), img.as_raw())
            .unwrap_or_else(|err| panic!("写出快照 {name}: {err}"));
    };

    // 第 1 拍：列表顶部（简体中文…Español 一带）。
    shot(&mut harness, "settings_zh_list_top.png");

    // 第 2 拍：滚到日文 / 韩文一带。
    if let Some(node) = harness.query_all_by_label("日本語").next() {
        node.scroll_to_me();
    }
    harness.run();
    shot(&mut harness, "settings_zh_list_cjk.png");

    // 第 3 拍：滚到越南语一带（拉丁扩展字形）。
    if let Some(node) = harness.query_all_by_label("Tiếng Việt").next() {
        node.scroll_to_me();
    }
    harness.run();
    shot(&mut harness, "settings_zh_list_viet.png");

    // 第 4 拍：滚到乌克兰语一带（西里尔 + 拉丁尾部）。
    if let Some(node) = harness.query_all_by_label("Українська").next() {
        node.scroll_to_me();
    }
    harness.run();
    shot(&mut harness, "settings_zh_list_cyrillic.png");

    // 第 5 拍：滚到列表末尾（Română / Nederlands 收尾）。
    if let Some(node) = harness.query_all_by_label("Nederlands").next() {
        node.scroll_to_me();
    }
    harness.run();
    shot(&mut harness, "settings_zh_list_tail.png");

    // 恢复默认语言，不把全局状态留在非默认语言（本测试未切语言，兜底复位）。
    assert!(orch_i18n::set_language(orch_i18n::DEFAULT_LANGUAGE));
}
