> 状态：✍ 草稿 ｜ 最后更新：2026-12-17 ｜ 上游来源：00_plan/PLAN.md v0.9

# docs

用途：入库的设计文档。规划过程稿（计划、调研、草图、候选图）在 `00_plan/`，不入库。

写入门槛：内容已在 `00_plan/PLAN.md` 里定稿——对应事项不在 PLAN 第 9 节的待确认清单里，或者已标明「待确认」。`decisions.md`、`spec.md`、`tech.md`、`art-style.md`、`pack-format.md` 不手改：改 PLAN.md，再运行 `00_plan/_tools/slice_plan_to_docs.py` 同步。`performance-map.md` 与本文件手动维护。

| 文件 | 管什么 | 状态 | 最后更新 | 下一动作 |
|---|---|---|---|---|
| [spec.md](spec.md) | 功能规格：目标、非目标、F-01–F-23 的验收口径 | ✍ 草稿 | 2026-12-17 | 无（A1–A31 已全定稿；转 ✅ 时连切片脚本的状态一起改） |
| [decisions.md](decisions.md) | 已定决策表 | ✍ 草稿 | 2026-12-17 | 无（同上） |
| [tech.md](tech.md) | 技术架构、目录结构、新功能落点、个人数据隔离 | ✍ 草稿 | 2026-12-17 | 无（11-04 已定稿 2026-12-17） |
| [art-style.md](art-style.md) | 美术规范：画风、白龙娘必须保留的特征、服装 5 组、小云、生产流程 | ✍ 草稿 | 2026-12-17 | 无 |
| [pack-format.md](pack-format.md) | 素材包目录、授权现状 | ✍ 草稿 | 2026-12-17 | M2-01 定 rig.json Schema 时补 TODO 四项 |
| [performance-map.md](performance-map.md) | 演奏映射：力度对照（定稿）、乐器清单 28 种、乐器 → 动作参数、指挥图示 | ✍ 草稿 | 2026-12-17 | 核实后删除「待核实」标注；新增乐器细化动作参数 |

上游：`00_plan/PLAN.md`（本机规划稿，不入库）
下游：`crates/` 各实现（未建）、`AGENTS.md` 的目录地图

状态取值：🕳 空 / ✍ 草稿 / ✅ 已确认 / ⚠ 过期

## 推荐读取顺序

1. `spec.md`——先知道要做什么
2. `decisions.md`——哪些已经定了，哪些还挂着待确认
3. `tech.md`——动代码之前读

## 不需要读的

- 做素材包时不用读 `tech.md` 的目录结构，读 `pack-format.md` 与 `art-style.md` 即可。
- `performance-map.md` 做演奏驱动（F-07）之前只需要看乐器清单与力度对照，动作参数一节等核实后再读。
