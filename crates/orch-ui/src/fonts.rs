//! 共享字体安装（M1 设置窗修复）：给 egui 显式挂系统字体 fallback，
//! 覆盖 18 种语言的自称名（한국어 / 日本語 / Tiếng Việt / Українська…）
//! 与全部界面文案的字形。
//!
//! 背景：egui 内置字体只有 Ubuntu-Light（拉丁 / 西里尔）与图标字体，
//! 中文、韩文、日文字形缺失；桌面 eframe 0.38 虽自带系统字体 provider
//! 兜底（`system_fonts` feature，默认开），但 kittest 无窗口链路拿不到它，
//! 快照因此缺字形。这里按固定候选表显式安装，产品（[`crate::app`] 的
//! App 初始化）与 orch-render 的 kittest 快照测试共用同一入口
//! [`install`]，保证快照字形与真机一致。
//!
//! 回退语义：[`FontDefinitions::default`] 的内置字体保留在家族列表最前
//! （拉丁仍走 Ubuntu-Light），系统字体按候选表顺序追加在其后——egui
//! 逐字体找字形，插入顺序即回退优先级。某台机器缺某个候选文件就静默
//! 跳过该条，剩余字体继续兜底，绝不 panic。构建期子集化在 M6-05 落地
//! （`assets/fonts/`），届时本模块改为加载仓库内字体并删除系统候选表。

use std::sync::Arc;

use eframe::egui;

/// 安装候选表：egui 字体名 → 按序尝试的候选文件（读到第一个为止）。
///
/// 只列 Windows 系统字体（M1 开发机方案）；非 Windows / 精简系统上全部
/// 缺文件时等价于未安装，回到 egui 内置字体的行为。
const FALLBACKS: &[(&str, &[&str])] = &[
    // 简体中文：微软雅黑
    ("msyh", &[r"C:\Windows\Fonts\msyh.ttc"]),
    // 繁体中文：微軟正黑體
    ("msjh", &[r"C:\Windows\Fonts\msjh.ttc"]),
    // 韩文：Malgun Gothic
    ("malgun", &[r"C:\Windows\Fonts\malgun.ttf"]),
    // 日文：游ゴシック Regular，退回 MS ゴシック
    (
        "yugoth",
        &[
            r"C:\Windows\Fonts\YuGothR.ttc",
            r"C:\Windows\Fonts\msgothic.ttc",
        ],
    ),
    // 拉丁扩展（越南语等）补漏：Segoe UI
    ("segoeui", &[r"C:\Windows\Fonts\segoeui.ttf"]),
    // 符号兜底：检查器齿轮 ⚙（U+2699）等，上面的中文字体里也没有。
    ("seguisym", &[r"C:\Windows\Fonts\seguisym.ttf"]),
];

/// 往 `ctx` 安装系统字体 fallback（产品 App 初始化与 kittest 快照共用）。
///
/// 可重复调用（后一次整体覆盖前一次）；只追加 Proportional 家族，不替换
/// egui 内置字体。
pub fn install(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    for (name, candidates) in FALLBACKS {
        let Some(bytes) = candidates.iter().find_map(|path| std::fs::read(path).ok()) else {
            // 本机没有这个候选文件：静默跳过，不报错不 panic。
            continue;
        };
        fonts.font_data.insert(
            (*name).to_owned(),
            Arc::new(egui::FontData::from_owned(bytes)),
        );
        // 追加在内置字体之后：拉丁字形仍由内置 Ubuntu-Light 优先命中。
        fonts
            .families
            .entry(egui::FontFamily::Proportional)
            .or_default()
            .push((*name).to_owned());
    }
    ctx.set_fonts(fonts);
}
