> 状态：✍ 草稿 ｜ 最后更新：2026-12-17 ｜ 上游来源：00_plan/PLAN.md v1.0 第 4、7 节

# 架构与目录

## 技术架构（建议，待 11-04 定稿）
```
音频 ─► orch-audio ─┐
MIDI ─► orch-midi ──┴► 声部轨（音符事件 + 响度）
                          │
   orch-seating(席位，可手动覆盖) ─► orch-scene(场景图：角色+乐器+椅子+谱架+舞台模板)
                          │
   orch-perform(乐器动作) + orch-conduct(指挥) ─► 每帧姿势参数
                          │
              orch-rig(骨骼/IK) ─► orch-render(wgpu：预览与离屏同一管线)
                          │
              orch-export(ProRes 4444 / PNG 序列 / WebM / qtrle)
```

- **UI**：egui + egui-wgpu，自绘舞台通过 PaintCallback 叠加在同一窗口。
- **多语言**：新增 `orch-i18n` crate；语言包用 Fluent（`.ftl`），放在仓库根目录 `locales/<语言标签>/main.ftl`，编译期内置 + 允许从用户目录运行时加载社区语言包；软件显示名也是语言包里的一个键。
- **文字栈（已定方向）**：首版用 egui 默认栈（覆盖拉丁 / 西里尔 / 中日韩），阿拉伯语、印地语、泰语**暂不进清单**。cosmic-text 按需接入，要点留给后人：接入点在 `orch-i18n` 的文本测量与绘制层（glyphon 本身基于 cosmic-text，主要工作是替换 egui 的 fonts / layout 路径或对舞台区自绘文本改走 cosmic-text）；需处理的只有 BiDi 与复杂 shaping 两类；接入与否不影响语言包数据格式，`.ftl` 不用改。
- **字体**：思源黑体 / Noto 系（SIL OFL）随软件附带；**构建期子集化已定**：工具用 Python fonttools 的 `pyftsubset`（Noto / 思源官方子集同款；Rust 生态没有维护良好的子集化库），输入 = 全部 18 种语言包字符集 ∪ 基础拉丁，合并生成**单份子集字体**（egui 单字体栈，运行时切语言不用换字体文件），产出进 `assets/fonts/`，脚本放 `tools/`，CI 需 `pip install fonttools`。
- **MIDI**：`orch-midi` 解析 `.mid`（类型 0 / 1），读取拍号 / 速度事件；库定 `midly 0.5`（现版 0.5.3，Unlicense 公有领域，零拷贝、支持 no_std 与实时 MIDI 事件；2023 年起未再发版，但 SMF 是四十年不变的老格式、该库覆盖 spec 边角案例，风险可接受）。
- **渲染**：wgpu；预览与导出共用管线；矢量小配件用 `resvg 0.51` 渲染（Apache-2.0 OR MIT，linebender 维护），静态配件按需缓存栅格化。**离屏导出（已定）**：无窗口渲染到 `Rgba8UnormSrgb` 纹理（usage 含 RENDER_ATTACHMENT | COPY_SRC），`copy_texture_to_buffer` 读回（缓冲行距 256 字节对齐）；渲染混合通常产出 premultiplied alpha，而 PNG / ProRes 消费 straight alpha，读回后转换，防透明边缘光晕（一手来源：learn-wgpu「Wgpu without a window」章节 + docs.rs wgpu TextureFormat）。**性能硬前提**：全部角色图层入纹理图集、按图集合批，禁止散纹理逐图层提交 draw call——这是「100 人 @60fps 不设编制上限」成立的前提。**100 人基准口径（M1 后建基准工具，M7 验收）**：三管编制 100 人全员动画，帧时间 p95 < 16.6 ms（60 fps），另记录 draw call 数与显存占用；GPU 性能 CI 测不了，以开发机跑分 + 每次渲染改动回归对比为准。
- **骨骼**：自研轻量格式——骨骼层级、插槽、附件图层、双骨 IK、绘制顺序切换；手指用「手型附件」切换。
- **headless 验收（A33 已定）**：`orch-render` 同时服务窗口预览与无窗口两路——无窗口路自建 `Instance/Device`（无 surface），渲染到 `Rgba8UnormSrgb` 纹理后 `copy_texture_to_buffer` 读回（与离屏导出同一管线）；egui 布局快照用 `egui_kittest`（官方 headless 测试工具，wgpu 渲染快照出 PNG，版本随 egui 0.38 锁定）。验收产物一律 PNG 进 `local/shots/`，CI 中渲染测试的后端可行性由 M1-07 核实后才进 workflow。
- **音频**：symphonia 0.6 解码（MPL-2.0，文件级 copyleft，与 GPL-3.0 主项目兼容；100% 安全 Rust，解码性能官方称在 FFmpeg ±15%），目标四格式核实通过：WAV / FLAC / OGG+Vorbis 默认启用，MP3 需显式开 feature flag；rodio / cpal 播放。
- **视频编码（A32 已定稿）**：捆绑 **ffmpeg（LGPL 构建）**，安装包与便携 zip 附带 ffmpeg.exe，经命令行调用（进程隔离、不链接库，LGPL 合规最干净）；分发时附 LGPL 许可文本与源码获取链接。编码映射：ProRes 4444 → `prores_ks`；WebM VP9 alpha → `libvpx-vp9`（auto-alpha）；qtrle → ffmpeg 内置编码器。PNG 序列与 WAV 走纯 Rust（`image` / `hound`），不经 ffmpeg。具体 LGPL 构建源在 M5-05 核实。
- **工程文件**：`orch-core` 领域模型序列化为 `.lorchestra`（JSON，`schemas/` 附 JSON Schema），撤销用命令模式、只覆盖席位 / 力度 / 表情三类编辑（F-18、F-21）；导出走工程快照（F-13）。
- **确定性**：`时间 t + 工程 → 画面` 是纯函数。

## 文件夹结构与个人数据隔离
```
llms-orchestra/                 ← 仓库根目录（就是现在这个目录）
├── AGENTS.md              agent 入口（≤60 行）：项目是什么、常用命令、目录地图、硬性约定、上下文入口
├── README.md              人类入口
├── current-state.md       现状一页（AI 入口，每次会话先读）
├── CONTRIBUTING.md        提交规范、PR 流程、如何贡献语言包与角色包
├── LICENSE                GPL-3.0（代码）
├── CHANGELOG.md
├── .gitignore             /00_plan/、/local/、/target/ 等整目录忽略
├── .gitattributes         二进制走 LFS
├── Cargo.toml
├── crates/
│   ├── orch-core          领域模型与时间轴（纯数据，无 IO；工程文件序列化、撤销命令）
│   ├── orch-audio         解码、重采样、响度分析
│   ├── orch-midi          MIDI 解析 → 音符事件；声部轨配对；拍号 / 速度
│   ├── orch-i18n          加载语言包，提供翻译接口
│   ├── orch-rig           2D 骨骼
│   ├── orch-perform       乐器演奏映射（乐器注册接口）+ 表情与服装规则
│   ├── orch-conduct       指挥图示解算（含「转身看观众」状态）
│   ├── orch-seating       席位布局（自动 + 手动覆盖；横竖排布）
│   ├── orch-scene         场景图 + 两种构图 + 舞台模板
│   ├── orch-render        wgpu 渲染（预览 / 离屏；图集合批）
│   ├── orch-export        帧流→视频
│   ├── orch-ui            egui 界面
│   └── orch-app           入口、配置、错误处理
├── locales/               界面语言包，一种语言一个目录
│   ├── zh-Hans/main.ftl   默认：简体中文（含软件显示名「大语言模型交响乐团」）
│   ├── zh-Hant/ en/ ru/ fr/ de/ pt/ es/ …
├── assets/                内置素材（许可与代码分开写）
│   ├── packs/gpt-dragon/  GPT 白龙娘角色包（CC BY-NC-SA 4.0）
│   ├── instruments/       Q 版乐器
│   ├── props/             椅子、谱架
│   ├── stages/            柴可夫斯基音乐厅、通用音乐厅
│   └── fonts/             思源黑体 / Noto 系字体（SIL OFL，构建期子集化）
├── schemas/               素材包、工程文件（.lorchestra）的 JSON Schema
├── docs/                  入库的设计文档：spec、decisions、tech、art-style、pack-format、performance-map、_INDEX
├── tools/                 开发脚本：素材校验、隐私检查
├── tests/fixtures/
├── .github/               CI、ISSUE / PR 模板、CODEOWNERS
├── 00_plan/               ★ 规划过程稿（计划、归档、调研、草图、候选图），不进仓库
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

**个人数据**：仓库里只放程序运行、构建、使用与扩展所需的内容。运行时数据在 `%APPDATA%\LLMsOrchestra\`；个人测试素材、导出视频、个人素材包草稿在 `local/` 或用户目录；个人配置 `config.local.toml`。防线：`.gitignore` + `tools/check_private`（提交前拦截 `00_plan/`、`local/`、音视频文件、含用户名的绝对路径），CI 再查一遍。
