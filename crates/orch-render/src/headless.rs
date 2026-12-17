//! 无窗口渲染管线（决策 A33：验收一律无窗口出 PNG）。
//!
//! 自建 [`wgpu::Instance`]（无 surface）→ `Device/Queue` → 渲染到
//! `Rgba8UnormSrgb` 离屏纹理（RENDER_ATTACHMENT | COPY_SRC）→
//! `copy_texture_to_buffer`（行距按 256 字节对齐）→ 读回 →
//! premultiplied→straight 转换 → RGBA8 直色像素。
//!
//! 这条管线是 M1-04 离屏导出与后续所有 headless 验收的地基：
//! 帧内容以 `FnOnce(&mut RenderPass)` 闭包注入（见 [`render_frame_pixels`]），
//! 本任务只提供最小实现，泛化抽象留给 M1-04。

use std::future::Future;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::{Context, Poll, Wake, Waker};

/// 清屏底色：深蓝黑（直观值，写入 Rgba8UnormSrgb 后即深色底）。
const TEST_BACKGROUND: wgpu::Color = wgpu::Color {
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
/// `paint` 在 render pass 内被调用——将来舞台图层的绘制就在这里注入
/// （M1-04 泛化的接缝，本任务不抽象）。pass 用 `forget_lifetime` 抹成
/// `'static`，与 egui-wgpu 调度 `CallbackTrait::paint` 的入参一致，
/// 这样 egui 回调与原生绘制能共用本函数。读回前做 premultiplied→straight。
pub(crate) fn render_frame_pixels(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    width: u32,
    height: u32,
    target: &wgpu::Texture,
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
                        load: wgpu::LoadOp::Clear(TEST_BACKGROUND),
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

/// premultiplied alpha → straight alpha（原地）。alpha 为 0/255 时按恒等处理。
fn premultiplied_to_straight(rgba: &mut [u8]) {
    for px in rgba.as_chunks_mut::<4>().0 {
        let a = u32::from(px[3]);
        if a == 0 || a == 255 {
            continue;
        }
        for c in &mut px[..3] {
            // 四舍五入：round(c * 255 / a)，钳在 255 以内。
            *c = ((u32::from(*c) * 255 + a / 2) / a).min(255) as u8;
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
    let pixels = render_frame_pixels(&device, &queue, width, height, &texture, paint);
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
    fn premultiplied_to_straight_unpremultiplies() {
        let mut px = [
            10, 20, 30, 0, // a=0：不动
            40, 50, 60, 255, // a=255：不动
            128, 64, 0, 128, // a=128：全部翻倍（128→255 舍入）
            200, 200, 200, 100, // a=100：钳 255
        ];
        premultiplied_to_straight(&mut px);
        assert_eq!(
            px,
            [
                10, 20, 30, 0, 40, 50, 60, 255, 255, 128, 0, 128, 255, 255, 255, 100
            ]
        );
    }
}
