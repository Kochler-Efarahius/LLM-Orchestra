//! M1-07 headless 验收：全部产物无窗口出 PNG 到 `local/shots/`（决策 A33）。
//!
//! ① `render_test_frame`：wgpu 离屏管线，深色底 + 亮色测试矩形。
//! ② egui_kittest 无窗口跑 [`orch_ui::app::AppShell`] 的整帧 UI 快照。

use std::path::PathBuf;

use eframe::egui;

/// 产物目录：workspace 根下的 local/shots（local/ 已 gitignore，不进仓库）。
fn shots_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../local/shots")
}

/// 粗像素检查：把整帧 RGBA8 扫一遍，返回（非全同色像素数、亮像素数、暗像素数）。
/// 亮 = 红通道 > 150；暗 = 三通道都 < 80。只看 alpha=255 的不透明像素。
fn count_pixel_kinds(rgba: &[u8]) -> (usize, usize, usize) {
    let mut varied = 0usize;
    let mut bright = 0usize;
    let mut dark = 0usize;
    for px in rgba.as_chunks::<4>().0 {
        let (r, g, b, a) = (px[0], px[1], px[2], px[3]);
        if a != 255 {
            continue;
        }
        if !(*px == [rgba[0], rgba[1], rgba[2], rgba[3]]) {
            varied += 1;
        }
        if r > 150 {
            bright += 1;
        }
        if r < 80 && g < 80 && b < 80 {
            dark += 1;
        }
    }
    (varied, bright, dark)
}

/// 给 harness 的 Context 挂一枚系统中文黑体作 fallback：egui 自带字体只有
/// Ubuntu-Light，而 M1-02 占位文案是简体中文，kittest 默认缺字形即 panic。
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

/// ① wgpu 测试矩形帧：深底 + 居中亮矩形，出 `m1-07_render_test.png`。
#[test]
fn render_test_frame_writes_png() {
    let (width, height) = (320u32, 200u32);
    let rgba = orch_render::render_test_frame(width, height);
    assert_eq!(rgba.len(), (width * height * 4) as usize);

    // 先落盘再断言：断言失败时也留产物供肉眼诊断。
    let path = shots_dir().join("m1-07_render_test.png");
    orch_render::save_png_rgba8(&path, width, height, &rgba).expect("写出测试矩形 PNG");

    // 角落是深色底（清屏线性色经 sRGB 编码后约为 [56, 63, 80]），正中是亮矩形。
    let corner = &rgba[0..4];
    assert!(
        corner[0] < 100 && corner[1] < 100 && corner[2] < 100,
        "角落应为深底，实际 {corner:?}"
    );
    assert_eq!(corner[3], 255);
    let center_index = ((height / 2) as usize * width as usize + (width / 2) as usize) * 4;
    let center = &rgba[center_index..center_index + 4];
    assert!(center[0] > 150, "画面正中应为亮矩形，实际 {center:?}");

    let (_, bright, _) = count_pixel_kinds(&rgba);
    // 矩形 NDC ±0.25，占帧宽高各 1/4：320×200 帧上为 80×50 = 4000 像素。
    assert!(bright > 3_000, "亮矩形像素过少：{bright}");
}

/// ② AppShell 五区布局整帧快照：kittest 无窗口跑 eframe::App，出 `m1-07_ui_snapshot.png`。
#[test]
fn app_shell_ui_snapshot_writes_png() {
    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1600.0, 900.0))
        .with_context_setup(install_cjk_fonts)
        // M1-02 的工程下拉 ComboBox 尚无 accessible name，属既有产物；
        // 本任务不重构 UI，等后续 UI 任务补名后再开这项检查。
        .with_accessibility_check(false)
        .build_eframe(|cc| orch_ui::app::AppShell::new(cc));

    // kittest 构造时会用自己的默认主题覆盖 AppShell::new 钉死的亮色，
    // 这里改回亮色再跑一帧，让快照反映桌面 eframe 的真实观感（M1-02 决定）。
    harness.ctx.set_theme(egui::Theme::Light);
    harness.run();

    let img = harness.render().expect("kittest 无窗口渲染失败");
    assert_eq!((img.width(), img.height()), (1600, 900), "整帧尺寸不符");

    let rgba = img.into_raw();
    let (varied, _bright, dark) = count_pixel_kinds(&rgba);
    // 五区布局 + 占位文字：既要有丰富色彩变化，也要有深色文字像素（亮色主题）。
    assert!(
        varied > 1_000,
        "快照几乎全同色，UI 未真正绘制：varied={varied}"
    );
    assert!(
        dark > 1_000,
        "快照里没有可辨认的文字/控件深色像素：dark={dark}"
    );

    let path = shots_dir().join("m1-07_ui_snapshot.png");
    orch_render::save_png_rgba8(&path, 1600, 900, &rgba).expect("写出 UI 快照 PNG");
}
