//! M1-04 离屏 alpha 验收：无窗口渲染半透明品红 → 读回转 straight → 出 PNG。
//!
//! 验收口径（PLAN）：导出的 PNG 带正确 straight alpha，品红测试图层边缘
//! 无光晕。判定设计：
//! 1. 半透明像素（矩形 A 全体 + 矩形 B 的 coverage 渐变带）转换后 RGB 必
//!    须回到纯品红 ±4 字节——不转换（偏暗 ≥35）或按字节域直接除（偏亮
//!    ≥56）都比这个容差大一个数量级，两类转换错误都会在此判负；
//! 2. B 的渐变带 alpha 随覆盖度单调向内增大，无反向跳变；
//! 3. alpha=0 的像素 RGB 必须全 0（不暴露未定义内容）。

use std::path::PathBuf;

use orch_render::{alpha_test_layout, render_alpha_test_frame, save_png_rgba8};

/// 品红 #FF007F 的 straight 读回目标值。
const MAGENTA: [u8; 3] = [255, 0, 127];
/// 半透明像素 straight RGB 的判定容差（字节）。sRGB 编解码 + 8bit 存储
/// 的舍入误差理论上限约 ±2；容差 4 已能区分「无光晕」与两类转换错误。
const HALO_TOLERANCE: i32 = 4;
/// 参与光晕判定的最小 alpha：a8 < 16 时 1 字节存储误差被 ×(255/a) 放大，
/// 8bit 预乘数据本身携带不了可靠的颜色信息，不参与判定。
const MIN_HALO_ALPHA: u8 = 16;

/// 产物目录：workspace 根下的 local/shots（local/ 已 gitignore，不进仓库）。
fn shots_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../local/shots")
}

fn pixel(rgba: &[u8], width: u32, x: i32, y: i32) -> [u8; 4] {
    let i = (y as u32 * width + x as u32) as usize * 4;
    rgba[i..i + 4].try_into().expect("坐标在帧内")
}

/// 品红判定：G 通道精确 0，R/B 在目标 ±容差内（黑边=偏暗、白边=偏亮）。
fn assert_magenta(px: [u8; 4], site: &str) {
    assert_eq!(px[1], 0, "{site}: G 通道应精确为 0，实际 {px:?}");
    for (value, target, name) in [(px[0], MAGENTA[0], "R"), (px[2], MAGENTA[2], "B")] {
        let d = i32::from(value) - i32::from(target);
        assert!(
            d.abs() <= HALO_TOLERANCE,
            "{site}: {name} 偏离品红 {d:+}（黑边/白边光晕），实际 {px:?}"
        );
    }
}

#[test]
fn alpha_offscreen_png_has_straight_alpha() {
    // 160×4=640 不满 256 对齐，读回缓冲带行距填充——顺带覆盖去填充路径。
    let (width, height) = (160u32, 120u32);
    let rgba = render_alpha_test_frame(width, height);
    assert_eq!(rgba.len(), (width * height * 4) as usize);

    // 先落盘再断言：断言失败也留产物供肉眼核验。
    let path = shots_dir().join("m1-04_alpha_offscreen.png");
    save_png_rgba8(&path, width, height, &rgba).expect("写出 alpha 探针 PNG");
    assert!(path.is_file(), "PNG 未生成：{}", path.display());

    let (rect_a, rect_b, smooth_px) = alpha_test_layout(width, height);

    // ① 全帧扫描：alpha=0 的像素 RGB 必须全 0（不得有未定义内容）。
    for (y, row) in rgba.chunks_exact((width * 4) as usize).enumerate() {
        for (x, px) in row.as_chunks::<4>().0.iter().enumerate() {
            if px[3] == 0 {
                assert!(px[..3] == [0, 0, 0], "透明像素 ({x},{y}) RGB 非零：{px:?}");
            }
        }
    }
    // 四角明确是透明底。
    for (x, y) in [
        (0, 0),
        (width as i32 - 1, 0),
        (0, height as i32 - 1),
        (width as i32 - 1, height as i32 - 1),
    ] {
        assert_eq!(
            pixel(&rgba, width, x, y),
            [0, 0, 0, 0],
            "({x},{y}) 应为透明底"
        );
    }

    // ② 矩形 A（半透明硬边）全体像素：a8≈128（0.5×255=127.5，后端舍入
    //    127/128），straight RGB 回到纯品红。这是转换错误最现形的区域。
    for y in rect_a.top()..rect_a.bottom() {
        for x in rect_a.left()..rect_a.right() {
            let px = pixel(&rgba, width, x, y);
            assert!(
                (125..=130).contains(&px[3]),
                "A ({x},{y}) alpha 应约 128，实际 {px:?}"
            );
            assert_magenta(px, &format!("A ({x},{y})"));
        }
    }

    // ③ 矩形 B 内部（避开边缘渐变带）：不透明品红，a8=255 走恒等路径。
    let band = smooth_px as i32;
    for y in (rect_b.top() + band)..(rect_b.bottom() - band) {
        for x in (rect_b.left() + band)..(rect_b.right() - band) {
            let px = pixel(&rgba, width, x, y);
            assert_eq!(px[3], 255, "B 内部 ({x},{y}) 应完全不透明，实际 {px:?}");
            assert_magenta(px, &format!("B 内部 ({x},{y})"));
        }
    }

    // ④ B 的左右渐变带（中心行）：由外向内 alpha 单调不降；a8 ≥ 16 的
    //    渐变像素 straight RGB ≈ 品红——「边缘无光晕」的直接证据。
    let cy = rect_b.cy.round() as i32;
    let bx0 = rect_b.left();
    let bx1 = rect_b.right();
    let left_band: Vec<[u8; 4]> = (-4i32..=1)
        .map(|k| pixel(&rgba, width, bx0 + k, cy))
        .collect();
    // 右侧带按「由外向内」顺序收集（x 递减）。
    let right_band: Vec<[u8; 4]> = (-2i32..=3)
        .rev()
        .map(|k| pixel(&rgba, width, bx1 - 1 + k, cy))
        .collect();
    for (side, band_px) in [("左", &left_band), ("右", &right_band)] {
        let alphas: Vec<u8> = band_px.iter().map(|px| px[3]).collect();
        for pair in alphas.windows(2) {
            assert!(
                pair[1] >= pair[0].saturating_sub(1),
                "B {side}渐变带 alpha 非单调（后端舍入 ±1 内允许）：{alphas:?}"
            );
        }
        let mut levels = alphas.clone();
        levels.sort_unstable();
        levels.dedup();
        assert!(
            levels.len() >= 4,
            "B {side}渐变带 alpha 档位过少，渐变未按 3px 三档覆盖率生成：{alphas:?}"
        );
        for (i, px) in band_px.iter().enumerate() {
            if px[3] >= MIN_HALO_ALPHA {
                assert_magenta(*px, &format!("B {side}渐变带第 {i} 像素"));
            }
        }
    }

    // ⑤ 场景健全性：帧里必须真的存在大量半透明像素（A 全体 + B 渐变带），
    //    防止场景被改坏后以上断言空转。
    let semi = rgba
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|px| (0 < px[3]) && (px[3] < 255))
        .count();
    assert!(
        semi >= 500,
        "半透明像素过少（{semi}），探针场景未按预期渲染"
    );
}
