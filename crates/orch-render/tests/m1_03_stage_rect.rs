//! M1-03 渲染最小闭环验收（决策 A33，无窗口出 PNG）：
//! kittest 跑整帧 [`orch_ui::app::AppShell`]——舞台预览区经 egui PaintCallback
//! 由 wgpu 绘制（深色清屏底 + 居中固定测试矩形），出 `local/shots/
//! m1-03_stage_rect.png`。窗口集成路径与 headless 快照走同一份
//! egui_wgpu Renderer + 同一回调（初始化都在 AppShell 构造处接线），
//! 绘制本体另有不经 UI 的烟测（src/stage.rs 单测），故无独立弹窗测试。

use std::path::PathBuf;

use eframe::egui;

/// 产物目录：workspace 根下的 local/shots（local/ 已 gitignore，不进仓库）。
fn shots_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../local/shots")
}

/// 品红测试矩形像素判据（sRGB 编码后约 [255, 0, 187]）：r 高、g 极低、
/// b 中高，留容忍带吸收不同后端的舍入差；深色底 [56, 63, 80] 与亮色主题
/// 控件（白底黑字）都落不进这条判据。
fn is_stage_rect_pixel(px: &[u8; 4]) -> bool {
    let [r, g, b, a] = *px;
    a == 255 && r > 180 && g < 80 && (120..=240).contains(&b)
}

#[test]
fn stage_rect_renders_in_stage_area() {
    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1600.0, 900.0))
        // 显式用急创建的 wgpu 渲染器（PREDICTABLE = 快照确定性输出）。kittest
        // 默认的 LazyRenderer 不转发 setup_eframe，cc.wgpu_render_state 会是
        // None；真机 eframe 窗口总是注入 RenderState，所以这里用急创建渲染器
        // 复刻窗口路，让 AppShell 构造处的舞台管线装挂真正发生（M1-03 接线）。
        .with_render_options(egui_wgpu::RendererOptions::PREDICTABLE)
        .wgpu()
        // 字体与产品 App 初始化走同一入口（orch_ui::fonts）：18 语言字形
        // 兜底，保证快照字形与真机一致。kittest 缺字形即 panic，兜底必须先挂。
        .with_context_setup(orch_ui::fonts::install)
        // 音轨的工程下拉 ComboBox 尚无 accessible name，属既有产物（M1-07 同款
        // 处理）；本任务不重构 UI，等后续 UI 任务补名后再开这项检查。
        .with_accessibility_check(false)
        .build_eframe(|cc| orch_ui::app::AppShell::new(cc));

    // kittest 构造时会用自己的默认主题覆盖 AppShell::new 钉死的亮色，
    // 这里改回亮色再跑一帧，让快照反映桌面 eframe 的真实观感（M1-02 决定）。
    harness.ctx.set_theme(egui::Theme::Light);
    harness.run();

    let img = harness.render().expect("kittest 无窗口渲染失败");
    assert_eq!((img.width(), img.height()), (1600, 900), "整帧尺寸不符");
    let width = img.width();
    let rgba = img.into_raw();

    // 先落盘再断言：断言失败时也留产物供肉眼诊断。
    let path = shots_dir().join("m1-03_stage_rect.png");
    orch_render::save_png_rgba8(&path, width, rgba.len() as u32 / 4 / width, &rgba)
        .expect("写出舞台测试矩形快照 PNG");

    // —— 矩形像素统计：数量、外接框、质心 ——
    let (mut count, mut sum_x, mut sum_y) = (0u64, 0u64, 0u64);
    let mut bbox = (u32::MAX, u32::MAX, 0u32, 0u32); // (min_x, min_y, max_x, max_y)
    for (i, px) in rgba.as_chunks::<4>().0.iter().enumerate() {
        if !is_stage_rect_pixel(px) {
            continue;
        }
        let x = (i % width as usize) as u32;
        let y = (i / width as usize) as u32;
        count += 1;
        sum_x += u64::from(x);
        sum_y += u64::from(y);
        bbox = (bbox.0.min(x), bbox.1.min(y), bbox.2.max(x), bbox.3.max(y));
    }

    // 舞台所在中央区外框（M1-02 布局：左/右面板各 320、顶栏 34、时间轴
    // 底部 120）：矩形必须整块落在中央区里，不许溢进面板或顶栏。
    const STAGE_REGION: (u32, u32, u32, u32) = (320, 34, 1280, 780);
    assert!(count > 50_000, "品红测试矩形像素过少：{count}");
    assert!(
        bbox.0 >= STAGE_REGION.0
            && bbox.1 >= STAGE_REGION.1
            && bbox.2 < STAGE_REGION.2
            && bbox.3 < STAGE_REGION.3,
        "测试矩形越出舞台中央区：bbox={bbox:?}"
    );
    // 几何固定：居中、占舞台宽高各 60%，矩形尺寸应有明显可观感的大小。
    assert!(
        bbox.2 - bbox.0 > 300 && bbox.3 - bbox.1 > 200,
        "测试矩形过小，不像 60% 占比：bbox={bbox:?}"
    );
    // 质心落在中央区的中间三分之一内（即大致居中，且随布局浮动有容忍带）。
    let (cx, cy) = (sum_x / count, sum_y / count);
    assert!(
        (560..1040).contains(&cx) && (190..624).contains(&cy),
        "测试矩形质心不在舞台中央附近：({cx},{cy})"
    );

    // 舞台预览框边角应是 wgpu 清屏的深色底，而不是亮色主题的面板底白。
    // 取外接框左上方向外围一点（仍在预览区内、矩形外）。
    let probe_x = 340usize;
    let probe_y = 100usize;
    let idx = (probe_y * width as usize + probe_x) * 4;
    let px = &rgba[idx..idx + 4];
    assert!(
        px[0] < 120 && px[1] < 120 && px[2] < 140 && px[3] == 255,
        "舞台预览区左上应为 wgpu 清屏深色底，实际 {px:?}"
    );
}
