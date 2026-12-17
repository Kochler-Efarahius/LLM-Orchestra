# 当前进度

2026-12-17 · 规划 v1.1 · M1 骨架开发中。总计划在本机 `00_plan/PLAN.md`，正式规格见 [docs/spec.md](docs/spec.md)。

历史计划已集中到 `00_plan/archive/`，开工跳过该目录。任务按现行主稿第 11 节的对应行核对。

## 已完成与下一步

- M1-01 工作区与 13 个 crate（996edab）、M1-06 隐私工具（f826f96）、M1-02 布局（0df515b）、M1-07 无窗口快照（c6a1dc1）、M1-10 语言包（b6fe517）已有提交。18 种语言 zh-Hans 默认，键集合一致由单测把关；设置窗已接真实语言单选，切换暂不持久化（留给 M6）。译文为机翻初稿，M6-03 统一校对。
- 设置窗验收修复（用户反馈后）：18 包补 settings-section-theme 缺键，orch-ui 显式安装 Windows 系统字体回退链（雅黑/正黑/Malgun/游ゴシック/Segoe），orch-i18n 新增源码引用键防回归扫描，亮色经 ThemePreference::Light 钉死（eframe 0.38 无 follow_system_theme 字段，已源码核实）。字体子集化仍按规划留 M6-05。
- M1-08 已收口（试用+复验两轮反馈全部落地）：子窗「归还」按钮删除、主窗占位取消（其余分区自动填充）、分区拖调上限放宽至 80..=4000（实际受窗口约束，舞台拖出后空缺可手动拉满），回收走拖回与关窗两条路径，btn-reembed/panel-detached-notice 死键清理，fmt/clippy/test 全绿。M1-09 换边已取消。
- M1-03 渲染最小闭环完成（2026-12-18）：舞台 PaintCallback 走 wgpu 清屏（深蓝黑）+ 居中品红测试矩形（占舞台约 60%），窗口路与 headless 快照共用同一回调（orch-render/src/stage.rs）；顺带修复 headless 读回行距错位 bug（宽度非 256 字节对齐时逐行错位，对 M1-04 离屏读回同样关键）；preview-placeholder 键已从 18 包删除。快照 local/shots/m1-03_stage_rect.png 验收。
- M1-04 离屏渲染 + straight alpha 完成（2026-12-18）：orch-render/src/headless.rs 落地离屏管线——透明底 + 半透明/软边品红测试图层真预乘渲染、sRGB 线性域 premultiplied→straight 转换（字节域直除会系统性调亮，已实测验证）、PNG 纯 Rust 写出；像素级断言渐变边缘无光晕、alpha=0 区纯净。快照 local/shots/m1-04_alpha_offscreen.png 验收。本机全量并行测试曾报 os error 1455（页面文件耗尽，-j 2 可过），CI 需留意 runner 内存。
- M1-05 CI 完成（2026-12-18）：`.github/workflows/ci.yml` 仅 main push 触发（直提 main 运营），Windows runner 跑 fmt+clippy+test（-j 2 防内存），DX12/WARP 软渲染与中文字体经真实 runner 验证通过；save_png_rgba8 落盘前自建目录（CI 干净 checkout 必炸点已修）。**首跑即绿**（run #1，约 5.5 分钟）：https://github.com/Kochler-Efarahius/LLM-Orchestra/actions/runs/50100773893
- **M1 全部完成**（2026-12-18）。下一里程碑 M2 角色包 v1 + 三乐器驱动（M2-01 orch-rig 骨骼核心起步），进入时按 PLAN 第 11 节细化验收，开工等用户指定。run-app.cmd 保持本地；子窗「黑底」仍待用户截图定位（疑系统标题栏装饰），自绘亮色标题栏为 M7 候选。
- 已有远端 [LLM-Orchestra](https://github.com/Kochler-Efarahius/LLM-Orchestra)，本地目录名保留。直提 main + push，提交标题中文在前英文在后。

## 本轮规划

- 两轮决策已并入。四区可分离，无换边。全窗拖入，双处同步静音与独奏，支持逐轨展开。
- F-32–36 手动选人上场，默认带乐器，无轨也能逐人编排动作。新增巴拉莱卡琴、大炮（《1812序曲》版），共 30 种。F-34 按指定 MIDI 炮点和装填动画周期推荐门数、逐门轮换并提示缺口，声音仅来自导入音频。任务 M3-13、M4-13。
- 共点三区、交点留空、指挥后退一个身位。人物、乐器与道具检查静态及运动占用，允许正常遮挡。室内乐无指挥。各画幅独立保存布局。
- 主 MIDI 定节拍，CPAL 驱动预览，声底优先，导出明确选源、按快照逐帧渲染。新功能均为规划，尚未实现。

## 待核实

- 历史 v5 和旧学院大厅调研不作验收基准。目标为莫斯科爱乐柴可夫斯基音乐厅 КЗЧ。核对近年实景及许可，再按用户指令出图。礼服、表情、角色分层和乐器图亦需确认。
- 白龙娘许可未确认，公开素材与 1.0 发布前须落实。隐私检查全量自报及示例媒体审核放行尚待处理。
- 验收只用无窗口快照，保存至 `local/shots/`。每次一项，不自动开工或出图。
