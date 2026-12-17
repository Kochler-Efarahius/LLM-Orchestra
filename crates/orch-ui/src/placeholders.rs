//! M1-02 骨架的全部占位文案（简中）。
//!
//! 正式做法是界面只写键名、文案进 `locales/<语言标签>/main.ftl`（M6-i18n 落地），
//! 本模块只是过渡期的唯一集中地，禁止在其他模块出现裸界面文案。

// —— 通用 ——

/// 无功能按钮的「更多」符号
pub const MENU_MORE: &str = "…"; // TODO(M6-i18n): 抽键进 locales
/// 各分区正文占位
pub const SECTION_PLACEHOLDER_BODY: &str = "（占位）"; // TODO(M6-i18n): 抽键进 locales

// —— 左面板：音轨 ——

/// 工程名下拉的默认项
pub const PROJECT_NAME_FALLBACK: &str = "untitled.orch"; // TODO(M6-i18n): 抽键进 locales
/// 左面板折叠按钮
pub const BTN_PANEL_COLLAPSE_LEFT: &str = "‹"; // TODO(M6-i18n): 抽键进 locales
/// 音轨列表标题
pub const TRACKS_TITLE: &str = "音轨"; // TODO(M6-i18n): 抽键进 locales
/// 音轨列表「新增」按钮
pub const TRACKS_ADD: &str = "+"; // TODO(M6-i18n): 抽键进 locales
/// 音轨列表的筛选行占位
pub const TRACKS_FILTER_HINT: &str = "范围筛选 · MIDI · 链接（占位）"; // TODO(M6-i18n): 抽键进 locales
/// 空轨行名前缀（后接序号）
pub const TRACK_ROW_NAME: &str = "音轨"; // TODO(M6-i18n): 抽键进 locales
/// 空轨行的备注
pub const TRACK_ROW_EMPTY_NOTE: &str = "（空轨）"; // TODO(M6-i18n): 抽键进 locales
/// 左面板底部按钮：识别乐器
pub const BTN_RECOGNIZE_INSTRUMENTS: &str = "识别乐器"; // TODO(M6-i18n): 抽键进 locales
/// 左面板底部按钮：自动排位
pub const BTN_AUTO_SEATING: &str = "自动排位"; // TODO(M6-i18n): 抽键进 locales

// —— 右面板：检查器 ——

/// 检查器标题
pub const INSPECTOR_TITLE: &str = "检查器"; // TODO(M6-i18n): 抽键进 locales
/// 检查器右上角齿轮按钮（设置入口占位）
pub const BTN_INSPECTOR_SETTINGS: &str = "⚙"; // TODO(M6-i18n): 抽键进 locales
/// 右面板折叠按钮
pub const BTN_PANEL_COLLAPSE_RIGHT: &str = "›"; // TODO(M6-i18n): 抽键进 locales
/// 分区标题：项目
pub const SECTION_PROJECT: &str = "项目"; // TODO(M6-i18n): 抽键进 locales
/// 分区标题：乐队
pub const SECTION_BAND: &str = "乐队"; // TODO(M6-i18n): 抽键进 locales
/// 分区标题：场景
pub const SECTION_SCENE: &str = "场景"; // TODO(M6-i18n): 抽键进 locales
/// 分区标题：角色
pub const SECTION_ROLES: &str = "角色"; // TODO(M6-i18n): 抽键进 locales
/// 分区标题：导出
pub const SECTION_EXPORT: &str = "导出"; // TODO(M6-i18n): 抽键进 locales
/// 导出设置下方的导出视频按钮
pub const BTN_EXPORT_VIDEO: &str = "导出视频"; // TODO(M6-i18n): 抽键进 locales

// —— 中央：舞台 ——

/// 「编辑席位」开关
pub const TOGGLE_EDIT_SEATS: &str = "编辑席位"; // TODO(M6-i18n): 抽键进 locales
/// 画面信息占位（分辨率 / 帧率）
pub const STAGE_INFO_PLACEHOLDER: &str = "1920 × 1080 · 30 fps"; // TODO(M6-i18n): 抽键进 locales
/// 缩小按钮
pub const ZOOM_OUT: &str = "−"; // TODO(M6-i18n): 抽键进 locales
/// 当前缩放倍率占位
pub const ZOOM_LEVEL: &str = "100%"; // TODO(M6-i18n): 抽键进 locales
/// 放大按钮
pub const ZOOM_IN: &str = "+"; // TODO(M6-i18n): 抽键进 locales
/// 预览框中央提示（M1-03 起在此渲染舞台）
pub const PREVIEW_PLACEHOLDER: &str = "预览画面（M1-03 起在此渲染舞台）"; // TODO(M6-i18n): 抽键进 locales
/// 表情图例标题
pub const LEGEND_TITLE: &str = "表情图例"; // TODO(M6-i18n): 抽键进 locales
/// 表情图例条目占位
pub const LEGEND_ITEMS: &[&str] = &["pp", "mf", "f", "ff", "走神"]; // TODO(M6-i18n): 抽键进 locales

// —— 时间轴（通栏） ——

/// 走带控制：播放
pub const TL_PLAY: &str = "播放"; // TODO(M6-i18n): 抽键进 locales
/// 走带控制：暂停
pub const TL_PAUSE: &str = "暂停"; // TODO(M6-i18n): 抽键进 locales
/// 走带控制：A-B 循环
pub const TL_AB_LOOP: &str = "A-B 循环"; // TODO(M6-i18n): 抽键进 locales
/// 走带控制：慢放
pub const TL_SLOW: &str = "慢放"; // TODO(M6-i18n): 抽键进 locales
/// 走带控制：逐帧步进
pub const TL_STEP: &str = "逐帧"; // TODO(M6-i18n): 抽键进 locales
/// 当前时间 / 总时长占位
pub const TL_TIME_PLACEHOLDER: &str = "00:00 / 00:00"; // TODO(M6-i18n): 抽键进 locales
/// 小节标尺区占位文字
pub const TL_RULER_PLACEHOLDER: &str = "小节标尺（占位）"; // TODO(M6-i18n): 抽键进 locales

// —— 状态栏 ——

/// 软件显示名
pub const STATUS_APP_NAME: &str = "大语言模型交响乐团"; // TODO(M6-i18n): 抽键进 locales
/// 状态文案：就绪
pub const STATUS_STATE_READY: &str = "状态：就绪"; // TODO(M6-i18n): 抽键进 locales
/// 界面语言占位
pub const STATUS_LANGUAGE: &str = "语言：简体中文"; // TODO(M6-i18n): 抽键进 locales
/// 版本占位
pub const STATUS_VERSION: &str = "版本 v0.1.0"; // TODO(M6-i18n): 抽键进 locales
