//! 舞台画面（M1-03 最小闭环）：清屏底色 + 居中固定测试矩形，经 egui
//! PaintCallback 由 wgpu 绘制。
//!
//! 窗口预览与 headless 快照共用同一份绘制代码（tech.md「预览与导出共用
//! 管线」，决策 A33）：两条路最终都走 `egui_wgpu::Renderer`，本模块只回答
//! 「回调往 render pass 里画什么」。分三个接缝：
//! 1. UI 侧 [`paint_callback`] 把 [`StageRectCallback`] 包成
//!    `epaint::PaintCallback` 交给 egui（orch-ui 不触碰 wgpu 类型）；
//! 2. App 启动时调 [`install_stage_resources`] 把管线存进 Renderer 的
//!    `callback_resources`——窗口路与 kittest 路都经 eframe
//!    `CreationContext::wgpu_render_state` 拿到同一份 RenderState，
//!    所以这是两条路共同的初始化点；
//! 3. 绘制时 egui-wgpu 已把 render pass 的 viewport 设为回调矩形
//!    （物理像素，见 egui-wgpu renderer.rs 的 Primitive::Callback 分支），
//!    [`StageRectCallback::paint`] 按 NDC 画即映射到该矩形上。

use std::sync::Arc;

/// 舞台 WGSL：实例 0 铺满回调矩形当清屏底色（深蓝黑，与 [`crate::headless`]
/// 测试帧同一底色），实例 1 画居中测试矩形
/// （NDC 半宽/半高 0.6，占舞台宽高各 60%，四周留底色边环便于辨认清屏
/// 范围）。无顶点缓冲，按 vertex_index 展开角点；颜色按实例号在片元里挑。
const STAGE_WGSL: &str = r#"
struct VsOut {
    @builtin(position) pos: vec4<f32>,
    // flat 插值：整个图元共用一个实例号，供片元选颜色。
    @location(0) @interpolate(flat) layer: u32,
};

@vertex
fn vs_main(@builtin(vertex_index) vi: u32, @builtin(instance_index) layer: u32) -> VsOut {
    var corners = array<vec2<f32>, 4>(
        vec2<f32>(-1.0, -1.0),
        vec2<f32>(1.0, -1.0),
        vec2<f32>(-1.0, 1.0),
        vec2<f32>(1.0, 1.0),
    );
    // 矩形几何固定不随机：居中，NDC ±0.6 = 全幅 ±1 的 60%，即占舞台
    // 宽高各 60%。
    let half_extent = select(1.0, 0.6, layer == 1u);
    var out: VsOut;
    out.pos = vec4<f32>(corners[vi] * half_extent, 0.0, 1.0);
    out.layer = layer;
    return out;
}

@fragment
fn fs_main(out: VsOut) -> @location(0) vec4<f32> {
    // 品红测试矩形（#FF007F 的线性分量），与深色底对比明显。
    if (out.layer == 1u) {
        return vec4<f32>(1.0, 0.0, 127.0 / 255.0, 1.0);
    }
    return vec4<f32>(0.04, 0.05, 0.08, 1.0);
}
"#;

/// 存进 `egui_wgpu::Renderer::callback_resources` 的舞台管线资源。
///
/// 一个 Renderer 只服务一个设备与一个目标格式（eframe 主窗/子窗共享一份，
/// kittest 每个 harness 自建一份），所以存单条管线即可，不做跨设备缓存。
pub struct StageResources {
    pipeline: Arc<wgpu::RenderPipeline>,
}

/// 把舞台绘制管线装进 egui-wgpu 渲染器（App 构造时调用一次）。
///
/// 之后每帧 [`StageRectCallback::paint`] 从 `callback_resources` 取用；
/// `Arc` 包一层是因为 `RenderPass<'static>` 要求管线活得比 pass 长。
pub fn install_stage_resources(
    device: &wgpu::Device,
    target_format: wgpu::TextureFormat,
    renderer: &mut egui_wgpu::Renderer,
) {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("orch_render_stage_wgsl"),
        source: wgpu::ShaderSource::Wgsl(STAGE_WGSL.into()),
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("orch_render_stage_pipeline"),
        layout: None, // 自动布局：着色器无绑定资源。
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs_main"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format: target_format,
                blend: None, // 不透明覆盖写入，不走 egui 的 premultiplied 混合。
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleStrip,
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });
    renderer.callback_resources.insert(StageResources {
        pipeline: Arc::new(pipeline),
    });
}

/// 舞台绘制回调：窗口预览与 headless 快照共用的唯一绘制入口。
pub struct StageRectCallback;

impl egui_wgpu::CallbackTrait for StageRectCallback {
    fn paint(
        &self,
        _info: egui::epaint::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &egui_wgpu::CallbackResources,
    ) {
        let Some(resources) = callback_resources.get::<StageResources>() else {
            // 缺资源说明启动时装管线这步被漏掉（见 install_stage_resources）；
            // 宁可这一帧留空，也不要 panic 拖垮整窗渲染。
            return;
        };
        // egui-wgpu 已把 viewport 设为回调矩形，NDC 直接映射其上；
        // 两个实例：满幅底色 + 居中测试矩形。
        render_pass.set_pipeline(&resources.pipeline);
        render_pass.draw(0..4, 0..2);
    }
}

/// 把舞台回调包成 egui 的 PaintCallback（UI 侧只挂这个，不触碰 wgpu 类型）。
pub fn paint_callback(rect: egui::Rect) -> egui::epaint::PaintCallback {
    egui_wgpu::Callback::new_paint_callback(rect, StageRectCallback)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::headless::{TEST_BACKGROUND, create_device_queue, render_frame_pixels};
    // 烟测按 trait 入参约定直接调 paint，需要把 trait 引入作用域。
    use egui_wgpu::CallbackTrait as _;

    /// 窗口路冒烟（不弹真窗）：按 egui-wgpu 调用回调的同一约定
    /// （viewport = 回调矩形 + RenderPass<'static>）直接渲染一帧，
    /// 验证「装管线 → 取资源 → 绘制」整条链路；真实窗口集成由
    /// kittest 整帧快照（tests/m1_03_stage_rect.rs）覆盖。
    #[test]
    fn stage_callback_paints_clear_and_rect() {
        let (width, height) = (160u32, 120u32);
        let target_format = wgpu::TextureFormat::Rgba8UnormSrgb;
        let (device, queue) = create_device_queue();
        let mut renderer = egui_wgpu::Renderer::new(
            &device,
            target_format,
            egui_wgpu::RendererOptions::PREDICTABLE,
        );
        install_stage_resources(&device, target_format, &mut renderer);

        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("orch_render_stage_smoke_target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: target_format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        // egui-wgpu 在调度 paint 前会把 viewport 设成回调矩形；这里
        // viewport 取整块纹理，等价于舞台矩形铺满整个回调区域。
        let full = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(160.0, 120.0));
        let info = egui::epaint::PaintCallbackInfo {
            viewport: full,
            clip_rect: full,
            pixels_per_point: 1.0,
            screen_size_px: [width, height],
        };

        let pixels = render_frame_pixels(
            &device,
            &queue,
            width,
            height,
            &texture,
            TEST_BACKGROUND,
            |pass| {
                pass.set_viewport(0.0, 0.0, width as f32, height as f32, 0.0, 1.0);
                StageRectCallback.paint(info, pass, &renderer.callback_resources);
            },
        );

        // 四角是清屏底色（sRGB 后约 [56, 63, 80]），正中是品红矩形。
        for (x, y) in [
            (0, 0),
            (width - 1, 0),
            (0, height - 1),
            (width - 1, height - 1),
        ] {
            let idx = (y as usize * width as usize + x as usize) * 4;
            let px = &pixels[idx..idx + 4];
            assert!(
                px[0] < 100 && px[1] < 100 && px[2] < 120 && px[3] == 255,
                "({x},{y}) 应为深色底，实际 {px:?}"
            );
        }
        let center = ((height / 2) as usize * width as usize + (width / 2) as usize) * 4;
        let px = &pixels[center..center + 4];
        assert!(
            px[0] > 180 && px[1] < 80 && (120..=240).contains(&px[2]) && px[3] == 255,
            "正中应为品红矩形，实际 {px:?}"
        );
    }
}
