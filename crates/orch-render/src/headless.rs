//! 无窗口渲染管线（决策 A33：验收一律无窗口出 PNG）。
//!
//! 自建 [`wgpu::Instance`]（无 surface）→ `Device/Queue` → 渲染到
//! `Rgba8UnormSrgb` 离屏纹理（RENDER_ATTACHMENT | COPY_SRC）→
//! `copy_texture_to_buffer`（行距按 256 字节对齐）→ 读回 →
//! premultiplied→straight 转换 → RGBA8 直色像素。
//!
//! 这条管线是离屏导出与后续所有 headless 验收的地基：
//! 帧内容以 `FnOnce(&mut RenderPass)` 闭包注入（见 [`render_frame_pixels`]，
//! M1-04 起清屏色可指定，透明底导出传 [`wgpu::Color::TRANSPARENT`]）；
//! 现成测试场景：[`render_test_frame`]（不透明矩形）与
//! [`render_alpha_test_frame`]（半透明品红 alpha 探针，M1-04）。

use std::future::Future;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Wake, Waker};

/// 清屏底色：深蓝黑（直观值，写入 Rgba8UnormSrgb 后即深色底）。
pub(crate) const TEST_BACKGROUND: wgpu::Color = wgpu::Color {
    r: 0.04,
    g: 0.05,
    b: 0.08,
    a: 1.0,
};

/// 测试矩形的 WGSL 着色器：无顶点缓冲，按 vertex_index 展开成居中矩形
/// （NDC 半宽/半高 0.25，即占画面宽高各一半），亮橙色不透明填充。
const TEST_RECT_WGSL: &str = r#"
struct VsOut {
    @builtin(position) pos: vec4<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) i: u32) -> VsOut {
    var corners = array<vec2<f32>, 4>(
        vec2<f32>(-0.25, -0.25),
        vec2<f32>(0.25, -0.25),
        vec2<f32>(-0.25, 0.25),
        vec2<f32>(0.25, 0.25),
    );
    var out: VsOut;
    out.pos = vec4<f32>(corners[i], 0.0, 1.0);
    return out;
}

@fragment
fn fs_main() -> @location(0) vec4<f32> {
    return vec4<f32>(0.95, 0.63, 0.12, 1.0);
}
"#;

/// 轻量单线程 `block_on`：`wgpu` 的 adapter/device 请求是 async，
/// 本 crate 不引入 pollster 等额外依赖，用 `std::task::Wake` + 线程 park 实现。
fn block_on<T>(fut: impl Future<Output = T>) -> T {
    /// park/unpark 唤醒桥：wgpu 内部线程唤醒本 future 时 unpark。
    struct ThreadWake {
        thread: std::thread::Thread,
        woken: AtomicBool,
    }
    impl Wake for ThreadWake {
        fn wake(self: Arc<Self>) {
            self.wake_by_ref();
        }
        fn wake_by_ref(self: &Arc<Self>) {
            self.woken.store(true, Ordering::Release);
            self.thread.unpark();
        }
    }

    let mut fut = std::pin::pin!(fut);
    let state = Arc::new(ThreadWake {
        thread: std::thread::current(),
        woken: AtomicBool::new(false),
    });
    let waker = Waker::from(state.clone());
    let mut cx = Context::from_waker(&waker);
    loop {
        match fut.as_mut().poll(&mut cx) {
            Poll::Ready(value) => return value,
            Poll::Pending => {
                while !state.woken.swap(false, Ordering::Acquire) {
                    std::thread::park();
                }
            }
        }
    }
}

/// 自建无 surface 的 GPU 上下文。
///
/// adapter 请求不绑定 surface，因此 headless/CI（含软件光栅器）都能出设备。
pub(crate) fn create_device_queue() -> (wgpu::Device, wgpu::Queue) {
    let instance = wgpu::Instance::default();
    let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))
        .expect("无窗口管线找不到可用 GPU adapter");
    let device_desc = wgpu::DeviceDescriptor {
        label: Some("orch_render_headless"),
        ..wgpu::DeviceDescriptor::default()
    };
    block_on(adapter.request_device(&device_desc)).expect("无窗口管线创建 Device 失败")
}

/// 把一帧画面渲染进离屏纹理并读回 RGBA8 直色（straight alpha）像素。
///
/// `clear` 是 pass 清屏色：不透明场景传 [`TEST_BACKGROUND`]，透明底导出
/// 传 [`wgpu::Color::TRANSPARENT`]（M1-04 起开放此参数）。`paint` 在
/// render pass 内被调用——舞台图层的绘制就在这里注入。pass 用
/// `forget_lifetime` 抹成 `'static`，与 egui-wgpu 调度
/// `CallbackTrait::paint` 的入参一致，这样 egui 回调与原生绘制能共用本函数。
///
/// 读回字节是「线性混合、sRGB 编码」的 premultiplied 数据，出参前做
/// premultiplied→straight（见 [`premultiplied_to_straight`]）。
pub(crate) fn render_frame_pixels(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    width: u32,
    height: u32,
    target: &wgpu::Texture,
    clear: wgpu::Color,
    paint: impl FnOnce(&mut wgpu::RenderPass<'static>),
) -> Vec<u8> {
    let view = target.create_view(&wgpu::TextureViewDescriptor::default());
    // 行距必须 256 字节对齐（copy_texture_to_buffer 硬性要求）。
    let bytes_per_pixel = 4u32;
    let bytes_per_row = (width * bytes_per_pixel).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT)
        * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let padded_size = bytes_per_row as u64 * height as u64;

    let staging = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("orch_render_headless_readback"),
        size: padded_size,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
        label: Some("orch_render_headless_encode"),
    });
    {
        let mut pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("orch_render_headless_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(clear),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..wgpu::RenderPassDescriptor::default()
            })
            .forget_lifetime();
        paint(&mut pass);
    }
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: target,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &staging,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(bytes_per_row),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    queue.submit(Some(encoder.finish()));

    let slice = staging.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |result| {
        tx.send(result).expect("map 回调通道已断");
    });
    // Wait：阻塞到队列空、map 回调已触发，之后 recv 只是取回结果。
    device
        .poll(wgpu::PollType::wait_indefinitely())
        .expect("poll 失败");
    rx.recv()
        .expect("map 回调未触发")
        .expect("读回缓冲 map 失败");

    let padded: Vec<u8> = slice.get_mapped_range().expect("映射读失败")[..].to_vec();
    staging.unmap();

    // 去掉行距填充：按缓冲的真实行距逐行取前 width*4 字节。必须按
    // bytes_per_row 切源行——在平坦缓冲上按 row_bytes 切会在 width*4 不
    // 满 256 对齐时（如 160×4=640）把后续行整体错位（M1-03 烟测暴露）。
    let row_bytes = (width * bytes_per_pixel) as usize;
    let stride = bytes_per_row as usize;
    let mut pixels = vec![0u8; row_bytes * height as usize];
    for (dst_row, src_row) in pixels
        .chunks_exact_mut(row_bytes)
        .zip(padded.chunks_exact(stride))
    {
        dst_row.copy_from_slice(&src_row[..row_bytes]);
    }
    premultiplied_to_straight(&mut pixels);
    pixels
}

/// IEC 61966-2-1 sRGB 编码分量 → 线性分量（0..1 域）。
fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// 线性分量 → sRGB 编码分量（0..1 域）。
fn linear_to_srgb(c: f32) -> f32 {
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// premultiplied alpha → straight alpha（原地）。
///
/// 为什么在 f32 线性域做、而不是按字节直接除：wgpu 对 `Rgba8UnormSrgb`
/// 目标遵循 Vulkan/D3D 语义，**在线性空间混合、写回时才 sRGB 编码**——读
/// 到的半透明像素字节是「线性预乘后再编码」的值，正确的去预乘是
/// `enc(dec(rgb) / alpha)`（任务口径 `rgb' = rgb / max(alpha, 1)` 中的 rgb
/// 即线性分量；alpha 归一化后落在 (0,1]，a=0 已单独短路，无需 max）。
/// 若在编码域直接 `rgb/a`，半透明像素会被系统性调亮：#FF007F 在 a8=128
/// 时蓝通道会从 127 漂到 183，透明边缘叠出一圈粉白光晕——正是本里程碑
/// 要消灭的缺陷。f32 域转换只做一次最终舍入，误差 ≤1 字节；8bit 字节域
/// 除法要经历「预乘舍入 + 除法舍入」两次量化，低 alpha 处损失更大。
///
/// 边界处理：a=255 恒等（不透明像素逐位不动）；a=0 的 RGB 在 straight
/// 语义下无定义（预乘为 0 时不携带任何信息），强制置黑，保证读回内容
/// 确定，不暴露未定义字节。
fn premultiplied_to_straight(rgba: &mut [u8]) {
    for px in rgba.as_chunks_mut::<4>().0 {
        let a = px[3];
        if a == 255 {
            continue;
        }
        if a == 0 {
            px[..3].fill(0);
            continue;
        }
        let alpha = f32::from(a) / 255.0;
        for c in &mut px[..3] {
            let lin = srgb_to_linear(f32::from(*c) / 255.0);
            let enc = linear_to_srgb((lin / alpha).clamp(0.0, 1.0));
            // 四舍五入回字节；float→int 转换天然饱和，clamp 只是表意。
            *c = (enc * 255.0 + 0.5) as u8;
        }
    }
}

/// 渲染最小测试帧：深色底 + 居中亮色矩形，返回 RGBA8 直色像素
/// （长度恰为 `width * height * 4`，无行距填充）。
///
/// M1-07 headless 验收的地基函数；`width`/`height` 至少为 1，否则 panic。
///
/// # Panics
/// 找不到 GPU adapter、创建设备失败或像素长度不符时 panic。
pub fn render_test_frame(width: u32, height: u32) -> Vec<u8> {
    assert!(
        width >= 1 && height >= 1,
        "帧尺寸至少 1×1，收到 {width}×{height}"
    );
    let (device, queue) = create_device_queue();

    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("orch_render_headless_target"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("orch_render_test_rect_wgsl"),
        source: wgpu::ShaderSource::Wgsl(TEST_RECT_WGSL.into()),
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("orch_render_test_rect_pipeline"),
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
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                blend: None,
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

    let paint = |pass: &mut wgpu::RenderPass<'_>| {
        pass.set_pipeline(&pipeline);
        pass.draw(0..4, 0..1);
    };
    let pixels = render_frame_pixels(
        &device,
        &queue,
        width,
        height,
        &texture,
        TEST_BACKGROUND,
        paint,
    );
    debug_assert_eq!(pixels.len(), (width * height * 4) as usize);
    pixels
}

/// alpha 探针帧的测试矩形（像素坐标；布局保证边界对齐整数像素）。
#[derive(Clone, Copy, Debug)]
pub struct PixelRect {
    /// 中心与半宽/半高（像素）。
    pub cx: f32,
    pub cy: f32,
    pub hw: f32,
    pub hh: f32,
}

impl PixelRect {
    /// 独占的像素边界（整数）：`[left, right) × [top, bottom)`。
    pub fn left(&self) -> i32 {
        (self.cx - self.hw).round() as i32
    }
    pub fn right(&self) -> i32 {
        (self.cx + self.hw).round() as i32
    }
    pub fn top(&self) -> i32 {
        (self.cy - self.hh).round() as i32
    }
    pub fn bottom(&self) -> i32 {
        (self.cy + self.hh).round() as i32
    }
}

/// alpha 探针帧布局（帧尺寸的纯函数，满足确定性要求）：
/// - 矩形 A（左）：半透明硬边品红，图层 alpha 0.5；
/// - 矩形 B（右）：不透明品红，边缘 3 px 内 coverage 渐变（片元 smoothstep）；
/// - 两块矩形之间与四周留透明底带。
///
/// 边界取整到整数像素，像素中心（x.5）永远不会落在硬边上，硬边无歧义。
/// 最小 128×96，再小两侧矩形放不下。
pub fn alpha_test_layout(width: u32, height: u32) -> (PixelRect, PixelRect, f32) {
    assert!(
        width >= 128 && height >= 96,
        "alpha 探针帧最小 128×96，收到 {width}×{height}"
    );
    let (w, h) = (width as f32, height as f32);
    let snap = |v: f32| v.round();
    let (hw, hh) = (snap(w * 0.11), snap(h * 0.32));
    let a = PixelRect {
        cx: snap(w * 0.28),
        cy: snap(h * 0.5),
        hw,
        hh,
    };
    let b = PixelRect {
        cx: snap(w * 0.72),
        cy: snap(h * 0.5),
        hw,
        hh,
    };
    // 渐变带宽 3 px：每侧恰好出现覆盖率 ≈0.074 / 0.5 / 0.926 三档半透明
    // 像素（加内部 1.0），低中高 alpha 都有样本参与光晕判定。
    (a, b, 3.0)
}

/// 生成 alpha 探针 WGSL：矩形边界与渐变带宽是 [`alpha_test_layout`] 的
/// 纯函数，直接烘焙成着色器常量，探针不设 uniform（省一条绑定布局）。
fn alpha_probe_wgsl(a: PixelRect, b: PixelRect, smooth_px: f32) -> String {
    format!(
        r#"
        struct VsOut {{
            @builtin(position) pos: vec4<f32>,
        }};

        @vertex
        fn vs_main(@builtin(vertex_index) vi: u32) -> VsOut {{
            // 全屏大三角铺满整帧；矩形归属判定放到片元按像素坐标做。
            var corners = array<vec2<f32>, 3>(
                vec2<f32>(-1.0, -1.0),
                vec2<f32>(3.0, -1.0),
                vec2<f32>(-1.0, 3.0),
            );
            var out: VsOut;
            out.pos = vec4<f32>(corners[vi], 0.0, 1.0);
            return out;
        }}

        // #FF007F 的线性分量：srgb_to_linear(127/255) ≈ 0.212231。片元输出
        // 线性色，硬件写入 Rgba8UnormSrgb 时编码，不透明像素读回恰为
        // 字节 (255, 0, 127)。
        const MAGENTA_LIN = vec3<f32>(1.0, 0.0, 0.212231);
        // 半透明图层的目标 alpha（读回 a8 ≈ 128）。
        const LAYER_ALPHA = 0.5;
        const SMOOTH_PX = {smooth:.1};

        fn sd_box(p: vec2<f32>, center: vec2<f32>, half: vec2<f32>) -> f32 {{
            // 像素点到轴对齐矩形边界的带符号距离：>0 在外，<0 在内。
            let q = abs(p - center) - half;
            return length(max(q, vec2<f32>(0.0, 0.0))) + min(max(q.x, q.y), 0.0);
        }}

        @fragment
        fn fs_main(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {{
            // frag.xy 本身就指向像素中心（x.5）：与整数边界对齐的矩形算
            // 出的距离恰为 0.5/1.5/…，硬边判定与渐变带宽都按此设计。
            let p = frag.xy;
            // A：硬边半透明；B：边缘 SMOOTH_PX px 内 coverage 渐隐。
            let in_a = sd_box(p, vec2<f32>({ax:.1}, {ay:.1}), vec2<f32>({ahw:.1}, {ahh:.1})) < 0.0;
            let cov_b = 1.0 - smoothstep(
                0.0, SMOOTH_PX,
                sd_box(p, vec2<f32>({bx:.1}, {by:.1}), vec2<f32>({bhw:.1}, {bhh:.1})),
            );
            let alpha = max(select(0.0, LAYER_ALPHA, in_a), cov_b);
            // premultiplied 输出：RGB 预乘 alpha 再交混合（One /
            // OneMinusSrcAlpha），与 egui 的合成方式一致。
            let rgb = MAGENTA_LIN * alpha;
            return vec4<f32>(rgb, alpha);
        }}
        "#,
        smooth = smooth_px,
        ax = a.cx,
        ay = a.cy,
        ahw = a.hw,
        ahh = a.hh,
        bx = b.cx,
        by = b.cy,
        bhw = b.hw,
        bhh = b.hh,
    )
}

/// 渲染 M1-04 alpha 探针帧并读回 straight alpha 像素。
///
/// 场景：透明底 + 左侧半透明硬边品红矩形（图层 alpha 0.5）+ 右侧不透明
/// 软边品红矩形（边缘 3 px coverage 渐变，即「抗锯齿边缘」）。混合走真实
/// premultiplied 合成（`PREMULTIPLIED_ALPHA_BLENDING`，egui 同款），所以
/// 任何转换错误都会在半透明像素上现形：不转换 → 偏暗发紫；按字节域直接
/// 除 → 偏亮出光晕。
///
/// # Panics
/// 帧尺寸小于 128×96、找不到 GPU adapter 或创建 Device 失败时 panic。
pub fn render_alpha_test_frame(width: u32, height: u32) -> Vec<u8> {
    let (rect_a, rect_b, smooth_px) = alpha_test_layout(width, height);
    let (device, queue) = create_device_queue();

    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("orch_render_alpha_probe_target"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("orch_render_alpha_probe_wgsl"),
        source: wgpu::ShaderSource::Wgsl(alpha_probe_wgsl(rect_a, rect_b, smooth_px).into()),
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("orch_render_alpha_probe_pipeline"),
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
                format: wgpu::TextureFormat::Rgba8UnormSrgb,
                // 真实 premultiplied 合成：只有走这条混合，读回数据才是
                // 真预乘，转换环节才被真正测试到。
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState {
            topology: wgpu::PrimitiveTopology::TriangleList,
            ..wgpu::PrimitiveState::default()
        },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });

    let paint = |pass: &mut wgpu::RenderPass<'_>| {
        pass.set_pipeline(&pipeline);
        pass.draw(0..3, 0..1);
    };
    // 透明底：探针帧必须存在真正的 alpha=0 区域。
    let pixels = render_frame_pixels(
        &device,
        &queue,
        width,
        height,
        &texture,
        wgpu::Color::TRANSPARENT,
        paint,
    );
    debug_assert_eq!(pixels.len(), (width * height * 4) as usize);
    pixels
}

/// 把 RGBA8 直色像素编码为 PNG 写盘（扩展名定格式，`.png`）。
///
/// # Errors
/// 像素长度与 `width * height * 4` 不符或写文件失败时返回 [`image::ImageError`]。
pub fn save_png_rgba8(
    path: &Path,
    width: u32,
    height: u32,
    rgba: &[u8],
) -> Result<(), image::ImageError> {
    let expected = width as usize * height as usize * 4;
    assert_eq!(
        rgba.len(),
        expected,
        "像素长度 {}/{} 与 {width}×{height}×RGBA 不符",
        rgba.len(),
        expected
    );
    let img = image::RgbaImage::from_raw(width, height, rgba.to_vec())
        .expect("from_raw 在长度校验后不会失败");
    // 父目录不存在就自建：`img.save` 不会创建目录，而 `local/` 不进仓库，
    // CI（干净 checkout）与本机首次跑测试时 `local/shots/` 都不存在。
    // 所有快照测试「先落盘再断言」的设计依赖这一步总能成功（M1-05 CI）。
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(image::ImageError::IoError)?;
    }
    img.save(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 立即唤醒一次的 pending future：验证 block_on 的 park/unpark 路径。
    struct WakeOnceNow(bool);
    impl Future for WakeOnceNow {
        type Output = u8;
        fn poll(mut self: std::pin::Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<u8> {
            if self.0 {
                Poll::Ready(7)
            } else {
                self.0 = true;
                cx.waker().wake_by_ref();
                Poll::Pending
            }
        }
    }

    #[test]
    fn block_on_resolves_ready_and_woken_futures() {
        assert_eq!(block_on(async { 1 + 1 }), 2);
        assert_eq!(block_on(WakeOnceNow(false)), 7);
    }

    #[test]
    fn premultiplied_to_straight_unpremultiplies_in_linear_domain() {
        // 期望字节全部由独立脚本按 IEC 61966-2-1 曲线预先算出（非实现自证）。
        let mut px = [
            10, 20, 30, 0, // a=0：straight 语义下无定义 → 强制置黑
            40, 50, 60, 255, // a=255：恒等（逐位不动）
            128, 64, 0, 128, // 半透明：线性域除 alpha 再编码
            200, 200, 200, 100, // 除小 alpha 后超 1 → 钳到 255
            188, 0, 92,
            128, // 探针帧半透明品红的真实存储值 → 复原 (255,0,127)
        ];
        premultiplied_to_straight(&mut px);
        assert_eq!(
            px,
            [
                0, 0, 0, 0, //
                40, 50, 60, 255, //
                175, 90, 0, 128, //
                255, 255, 255, 100, //
                255, 0, 127, 128, //
            ]
        );
    }

    #[test]
    fn premultiplied_to_straight_recovers_magenta_across_alpha_ramp() {
        // 品红 #FF007F 的预乘序列（预乘字节由独立脚本按 sRGB 曲线算出）：
        // 转换后 straight RGB 必须回到纯品红 ±1，不得随 alpha 系统性漂移
        // （黑边=整体偏暗、白边=整体偏亮，都会被这里的 ±1 判负）。
        // 注：a8 < 8 不进表——1 字节存储误差会被 ×(255/a) 放大（如 a8=1
        // 时蓝通道 ±60），这是 8bit 预乘数据的固有量化极限，不是转换缺陷。
        let premult_magenta = [
            (77u8, 34u8, 19u8),
            (137, 65, 64),
            (188, 92, 128),
            (229, 113, 200),
            (246, 123, 236),
        ];
        for (r, b, a) in premult_magenta {
            let mut px = [r, 0, b, a];
            premultiplied_to_straight(&mut px);
            let dr = i16::from(px[0]) - 255;
            let db = i16::from(px[2]) - 127;
            assert_eq!(px[1], 0, "a8={a}: G 通道应精确为 0，实际 {px:?}");
            assert!(
                dr.abs() <= 1 && db.abs() <= 1,
                "a8={a}: straight 偏离品红（R{dr:+} B{db:+}），出现黑边/白边，实际 {px:?}"
            );
        }
    }

    #[test]
    fn srgb_helpers_match_spec_anchors() {
        // IEC 61966-2-1 锚点：曲线实现若错，上面所有转换测试都会失真，
        // 所以这里直接对规范数值核对。
        let eps = 1e-4;
        let lin127 = srgb_to_linear(127.0 / 255.0);
        assert!((lin127 - 0.212_231).abs() < eps, "s2l(127/255)={lin127}");
        let enc = linear_to_srgb(0.212_231) * 255.0;
        assert!((enc - 127.0).abs() < 0.5, "l2s 编码 127 得 {enc}");
        assert!((srgb_to_linear(0.5) - 0.214_041).abs() < eps);
        assert!((linear_to_srgb(0.5) * 255.0 - 187.516).abs() < 0.05);
    }
}
