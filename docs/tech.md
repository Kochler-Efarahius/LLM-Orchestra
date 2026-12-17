> 状态：✅ 规划定稿 ｜ 最后更新：2026-12-17 ｜ 上游来源：00_plan/PLAN.md v1.1 第 4、7 节

# 架构与目录

## 技术架构
- **工程与时间**。orch-core 保存角色实例、可选声部引用、按人物组织的动作片段、各画幅布局及分段拍号和速度表。无音频时用单调时钟走带，无 MIDI 时以工程拍号、速度编辑，时长可手设。MIDI 保留原 tick 和 PPQ，音频用整数采样帧，拍点、时间、采样位置双向换算。4/4、120 BPM 开始，第 5 小节第 2 拍为 8.5 秒，第 9 小节改 3/4、96 BPM 后第 10 小节起点为 17.875 秒。
- **动作与占位**。orch-perform 合并自动演奏和个人片段，orch-conduct 求指挥动作，orch-rig 解骨骼及其局部碰撞体。orch-seating 将人物、乐器、道具的局部形状按朝向和姿态转入统一舞台坐标，先按外包范围筛选邻座，再检查足迹和高度区间，缓存保守的动作扫掠范围。编辑变动只更新受影响区域。orch-scene 组装场景，orch-render 负责投影。相机缩放不改变碰撞判定。
- **炮组编排**。orch-perform 按来源事件 ID 去重，按工程时间和稳定事件 ID 排序。同组使用相同的完整动画周期 D，取各成员所需周期的最大值。每个炮点 t 占用区间为 [t, t+D)，区间最大重叠数即该规则下的最低门数。同一时刻先释放到期席位，再按轮换顺序分配并推进游标。未分配事件不推进游标。结果按炮的稳定 ID 索引，换画幅或移动席位不改变顺序。
- **重放**。炮点映射、速度表、成员、排序或周期变化后重算全曲分配表，导出快照固定表与素材版本。定位、步进、循环回跳和分段导出按目标时刻恢复持续音、控制器、手编片段、各门炮的装填进度、烟雾余效与确定性微差。预览慢放不改变分配结果。

- **UI**。egui + egui-wgpu，舞台通过 PaintCallback 绘制，主窗和独立 viewport 共享编辑状态。音频回调不得获取 UI 锁。时间轴按可视区和行高裁剪，后台缓存分层波形峰值（最小、最大采样），放大到采样级再取原数据。
- **多语言**。立即执行 18 种语言同键同步，`orch-i18n` 加载 `locales/<语言标签>/main.ftl`。编译期内置并允许运行时加载社区包。显示名、乐器、角色与动作编辑、碰撞提示均使用键名。当前占位文案迁移列入 M1，M6 全面复核。
- **文字栈（已定方向）**：首版用 egui 默认栈（覆盖拉丁 / 西里尔 / 中日韩），阿拉伯语、印地语、泰语**暂不进清单**。cosmic-text 按需接入，要点留给后人：接入点在 `orch-i18n` 的文本测量与绘制层（glyphon 本身基于 cosmic-text，主要工作是替换 egui 的 fonts / layout 路径或对舞台区自绘文本改走 cosmic-text）；需处理的只有 BiDi 与复杂 shaping 两类；接入与否不影响语言包数据格式，`.ftl` 不用改。
- **字体**。随包附思源黑体 / Noto（SIL OFL）。构建期用 fonttools 的 pyftsubset 生成覆盖 18 包及基础拉丁的子集，缺字按需回退，覆盖社区语言和用户文字。脚本放 `tools/`，产物进 `assets/fonts/`，CI 检查字形。
- **MIDI**。orch-midi 用 midly 0.5.3 解析 type 0 / 1，保留来源、音符、音色、控制器、拍号与速度。按 F-01、F-19 拆合与归一化，炮点只订阅指定声部音高，音源按独立录音标识去重。
- **渲染**：wgpu；预览与导出共用管线；矢量小配件用 `resvg 0.51` 渲染（Apache-2.0 OR MIT，linebender 维护），静态配件按需缓存栅格化。**离屏导出（已定）**：无窗口渲染到 `Rgba8UnormSrgb` 纹理（usage 含 RENDER_ATTACHMENT | COPY_SRC），`copy_texture_to_buffer` 读回（缓冲行距 256 字节对齐）；渲染混合通常产出 premultiplied alpha，而 PNG / ProRes 消费 straight alpha，读回后转换，防透明边缘光晕（一手来源：learn-wgpu「Wgpu without a window」章节 + docs.rs wgpu TextureFormat）。**性能硬前提**：全部角色图层入纹理图集、按图集合批，禁止散纹理逐图层提交 draw call——这是「100 人 @60fps 不设编制上限」成立的前提。**100 人基准口径（M1 后建基准工具，M7 验收）**：三管编制 100 人全员动画，帧时间 p95 < 16.6 ms（60 fps），另记录 draw call 数与显存占用；GPU 性能 CI 测不了，以开发机跑分 + 每次渲染改动回归对比为准。
- **骨骼**：自研轻量格式——骨骼层级、插槽、附件图层、双骨 IK、绘制顺序切换；手指用「手型附件」切换。
- **headless 验收（A33 已定）**：`orch-render` 同时服务窗口预览与无窗口两路——无窗口路自建 `Instance/Device`（无 surface），渲染到 `Rgba8UnormSrgb` 纹理后 `copy_texture_to_buffer` 读回（与离屏导出同一管线）；egui 布局快照用 `egui_kittest`（官方 headless 测试工具，wgpu 渲染快照出 PNG，版本随 egui 0.38 锁定）。验收产物一律 PNG 进 `local/shots/`，CI 中渲染测试的后端可行性在 M1-05 用 Windows runner、DX12/WARP 和中文字体实际验证。
- **音频**。orch-audio 使用 Symphonia 0.6 解码 WAV、FLAC、OGG Vorbis 和 MP3（显式开启 MP3 支持），后台重采样、保音高变速并写有界缓冲，跳转丢弃旧数据。CPAL 直接输出，回调只消费就绪数据并按选源策略进行 32 位浮点叠加，检查输出峰值。按设备预计出声时间驱动预览，异常时回退到采样计数及延迟估计。记录缺数、跳转恢复和长曲同步偏差。
- **视频编码（A32 已定稿）**：捆绑 **ffmpeg（LGPL 构建）**，安装包与便携 zip 附带 ffmpeg.exe，经命令行调用（进程隔离、不链接库，LGPL 合规最干净）；分发时附 LGPL 许可文本与源码获取链接。编码映射：ProRes 4444 → `prores_ks`；WebM VP9 alpha → `libvpx-vp9`（auto-alpha）；qtrle → ffmpeg 内置编码器。PNG 序列与 WAV 走纯 Rust（`image` / `hound`），不经 ffmpeg。具体 LGPL 构建源在 M5-05 核实。
- **工程与导出**。按 F-18 保存相对路径和媒体特征，命令模式实现 F-21。orch-export 固定工程、实际音源、媒体版本和随机种子，检测源文件变化。离线按帧号求姿势，音频按相邻帧边界之差确定采样数，44.1 kHz、24 fps 时交替取 1837 和 1838，避免累计漂移。
- **确定性**：`时间 t + 工程 → 画面` 是纯函数。

## 文件夹结构与个人数据隔离
```
llms-orchestra/                 ← 仓库根目录（就是现在这个目录）
├── AGENTS.md              agent 入口（≤60 行）：项目是什么、常用命令、目录地图、硬性约定、上下文入口
├── README.md              人类入口
├── current-state.md       现状一页（AI 入口，每次会话先读）
├── CONTRIBUTING.md        提交规范、PR 流程、如何贡献语言包与角色包
├── LICENSE                GPL-3.0-or-later（代码）
├── CHANGELOG.md
├── .gitignore             /00_plan/、/local/、/target/ 等整目录忽略
├── .gitattributes         二进制走 LFS
├── Cargo.toml
├── crates/
│   ├── orch-core          工程、角色实例、动作片段、分段时间表、序列化和撤销
│   ├── orch-audio         解码、预读、重采样、波形、响度、变速与 CPAL 时钟
│   ├── orch-midi          MIDI 解析 → 音符事件；声部轨配对；拍号 / 速度
│   ├── orch-i18n          加载语言包，提供翻译接口
│   ├── orch-rig           2D 骨骼
│   ├── orch-perform       乐器演奏映射（乐器注册接口）+ 表情与服装规则
│   ├── orch-conduct       指挥图示解算（含「转身看观众」状态）
│   ├── orch-seating       布局、各画幅席位、碰撞检查与吸附
│   ├── orch-scene         场景图 + 两种构图 + 舞台模板
│   ├── orch-render        wgpu 渲染（预览 / 离屏；图集合批）
│   ├── orch-export        帧流→视频
│   ├── orch-ui            egui 界面
│   └── orch-app           入口、配置、错误处理
├── locales/               界面语言包，一种语言一个目录
│   ├── zh-Hans/main.ftl   默认：简体中文（含软件显示名「大语言模型交响乐团」）
│   ├── zh-Hant/ en/ ru/ fr/ de/ pt/ es/ …
├── assets/                内置素材（许可与代码分开写）
│   ├── packs/gpt-dragon/  GPT 白龙娘角色包（公开前确认许可）
│   ├── instruments/       Q 版乐器
│   ├── props/             椅子、谱架
│   ├── stages/            柴可夫斯基音乐厅、通用音乐厅
│   └── fonts/             思源黑体 / Noto 系字体（SIL OFL，构建期子集化）
├── schemas/               素材包、工程文件（.lorchestra）的 JSON Schema
├── docs/                  入库的设计文档：spec、decisions、tech、art-style、pack-format、performance-map、_INDEX
├── tools/                 开发脚本：素材校验、隐私检查
├── tests/fixtures/
├── .github/               CI、ISSUE / PR 模板、CODEOWNERS
├── 00_plan/               ★ 规划过程稿（含调研、草图、候选图），不进仓库
│   ├── PLAN.md            现行主稿，五份文档切片的唯一来源
│   └── archive/           历史快照，只读，开工、检索和同步默认跳过
└── local/                 ★ 个人数据（测试素材、导出结果、个人素材包草稿），不进仓库
```

**新功能落点表**

| 想加… | 放到 | 同时更新 |
|---|---|---|
| 新乐器 | `assets/instruments/` + `orch-perform` 注册映射 | `docs/performance-map.md` |
| 新 AI 角色包 | `assets/packs/<name>/`（纯数据） | `docs/pack-format.md` |
| 新舞台模板 | `assets/stages/` + `orch-scene` 模板注册 | README 截图 |
| 新导出格式 | `orch-export` | F-13 |
| 新界面文字 | 代码里只写键名，文案进 `locales/*/main.ftl` | 全部 18 种语言 |
| 新语言 | `locales/<标签>/main.ftl` | `orch-i18n` 的语言清单 |
| 新表情 / 服装规则 | `orch-perform` + 素材包 | F-08 / F-10 |

**个人数据**：仓库里只放程序运行、构建、使用与扩展所需的内容。运行时数据在 `%APPDATA%\LLMsOrchestra\`；个人测试素材、导出视频、个人素材包草稿在 `local/` 或用户目录；个人配置 `config.local.toml`。防线：`.gitignore` + `tools/check_private`（提交前拦截 `00_plan/`、`local/`、音视频文件、含用户名的绝对路径），CI 再查一遍。 配套示例 MIDI 和录音仅按审核后的文件清单放行，普通音视频仍拦截。当前检查工具尚未支持例外。
