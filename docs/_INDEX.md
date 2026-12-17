> 正式规划 v1.1 · 2026-12-17 · 功能规划定稿，实施中

# docs

用途：入库的设计文档。规划过程稿（计划、调研、草图、候选图）在 `00_plan/`，不入库。

写入门槛：内容已在 `00_plan/PLAN.md` 里定稿——对应事项不在 PLAN 第 9 节的待确认清单里，或者已标明「待确认」。`decisions.md`、`spec.md`、`tech.md`、`art-style.md`、`pack-format.md` 不手改：改 PLAN.md，再运行 `00_plan/_tools/slice_plan_to_docs.py` 同步。`performance-map.md` 与本文件手动维护。

| 文件 | 管什么 | 状态 | 最后更新 | 下一动作 |
|---|---|---|---|---|
| [spec.md](spec.md) | F-01–36 及验收，新增选人、乐器、碰撞与动作编辑见 F-32–36 | ✅ 已确认 | 2026-12-17 | 按里程碑验证 |
| [decisions.md](decisions.md) | 两轮复核后的产品与技术决策 | ✅ 已确认 | 2026-12-17 | 变更从主稿同步 |
| [tech.md](tech.md) | 13 个 crate、时钟、动作与碰撞、媒体与导出 | ✅ 已确认 | 2026-12-17 | 性能及设备需实测 |
| [art-style.md](art-style.md) | 角色特征、两套服装、小云与矢量配件 | ✅ 已确认 | 2026-12-17 | 美术产物另行确认 |
| [pack-format.md](pack-format.md) | 角色包、默认乐器、动作、碰撞体与许可 | ✅ 已确认 | 2026-12-17 | M2-01 细化 Schema |
| [performance-map.md](performance-map.md) | 30 种乐器、六档表情、手编与 MIDI 触发 | ✍ 部分待核 | 2026-12-17 | 核实指法和指挥图示 |

上游：`00_plan/PLAN.md`（本机规划稿，不入库）
下游为 `crates/` 各实现及 `AGENTS.md` 的目录地图。

状态取值：🕳 空 / ✍ 草稿 / ✅ 已确认 / ⚠ 过期

## 推荐读取顺序

1. `spec.md`——先知道要做什么
2. `decisions.md`——哪些已经定了，哪些还挂着待确认
3. `tech.md`——动代码之前读

## 不需要读的

- 开工和同步跳过 `00_plan/archive/`。五份切片只从 `00_plan/PLAN.md` 生成。

- 做素材包时不用读 `tech.md` 的目录结构，读 `pack-format.md` 与 `art-style.md` 即可。
- `performance-map.md` 做演奏驱动（F-07）之前只需要看乐器清单与力度对照，动作参数一节等核实后再读。
