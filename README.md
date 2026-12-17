# LLM's Orchestra（原 GPT-Orchestra）

**规划 v1.1 已定稿，当前处于 M1 原生界面与渲染骨架阶段。**

计划支持拖入多轨音频与 MIDI，也能直接选人上场、换乐器，在没有音轨时逐人编排动作。30 种乐器包含巴拉莱卡琴和《1812序曲》版大炮。人物、乐器和道具按演奏范围避让，成片可导出透明视频或音乐厅舞台画面。

| 要看什么 | 入口 |
|---|---|
| 现状、下一步、待确认 | [current-state.md](current-state.md) |
| 功能规格、决策、架构、美术与素材包规范 | [docs/_INDEX.md](docs/_INDEX.md) |
| 选人、动作、两件新增乐器与碰撞 | [功能规格 F-32–36](docs/spec.md) |
| 角色包格式与授权 | [素材包规范](docs/pack-format.md) |

在 Windows 安装支持 Rust 2024 edition 的工具链后，从仓库根目录运行 `cargo build`、`cargo test`，使用 `cargo run -p orch-app` 启动界面骨架。目前没有可用的完整演奏和导出功能。

代码采用 GPL-3.0-or-later。素材按各自许可提供。白龙娘角色包授权仍待确认，公开分发前核实。
