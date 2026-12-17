//! 面板 tear-out（拖出为独立子窗口，A35）的状态机与拖出 / 拖回判定。
//!
//! 停靠状态迁移、「指针出窗即分离」的拖出判定与「子窗回主窗即合回」的
//! 拖回判定都抽成纯函数，便于单测；egui/eframe 的接线在 [`crate::app`]
//! 与 [`crate::viewports`]。

use eframe::egui;
use orch_i18n::t;

/// 可拖出（tear-out）的四个面板区（A35：四区都要支持）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PanelId {
    /// 左：音轨。
    Tracks,
    /// 右：检查器。
    Inspector,
    /// 中：舞台。
    Stage,
    /// 底：时间轴。
    Timeline,
}

impl PanelId {
    /// 全部可拖出面板（固定顺序，[`TearoutState`] 的下标序）。
    pub const ALL: [PanelId; 4] = [
        PanelId::Tracks,
        PanelId::Inspector,
        PanelId::Stage,
        PanelId::Timeline,
    ];

    /// 面板区标题（加粗标签用；界面文字只写键名，文案经 orch-i18n 解析）。
    pub fn title(self) -> String {
        match self {
            PanelId::Tracks => t("tracks-title"),
            PanelId::Inspector => t("inspector-title"),
            PanelId::Stage => t("stage-title"),
            PanelId::Timeline => t("timeline-title"),
        }
    }

    /// 分离后子窗口（原生 viewport）的默认内尺寸。
    pub fn default_window_size(self) -> egui::Vec2 {
        match self {
            PanelId::Tracks | PanelId::Inspector => egui::vec2(340.0, 420.0),
            PanelId::Stage => egui::vec2(720.0, 520.0),
            PanelId::Timeline => egui::vec2(900.0, 160.0),
        }
    }

    /// 该面板分离后的子窗口 viewport id（主窗是 ROOT，与其区分开）。
    pub fn viewport_id(self) -> egui::ViewportId {
        // Id::unique 按来源哈希，同一来源每帧得到同一 id（viewport id 必须跨帧稳定）。
        egui::ViewportId(egui::Id::unique("orch_tearout_vp").with(self as u8))
    }
}

/// 面板停靠状态。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Dock {
    /// 嵌在主窗原区域。
    #[default]
    Docked,
    /// 已分离为独立原生子窗口。
    Detached,
}

/// 对停靠状态的迁移动作。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DockAction {
    /// 分离出主窗（拖出）。
    Detach,
    /// 回收嵌回主窗原位。
    Reembed,
}

/// 停靠状态机（纯函数）：非对称迁移，重复分离 / 重复回收都是幂等 no-op。
pub fn dock_transition(current: Dock, action: DockAction) -> Dock {
    match (current, action) {
        (Dock::Docked, DockAction::Detach) => Dock::Detached,
        (Dock::Detached, DockAction::Reembed) => Dock::Docked,
        (current, _) => current,
    }
}

/// 四个面板的停靠状态集合（下标序即 [`PanelId::ALL`]）。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct TearoutState {
    docks: [Dock; PanelId::ALL.len()],
    /// 拖回检测武装位（下标同 [`PanelId::ALL`]；见 [`drag_back_outcome`]）。
    drag_back_armed: [bool; PanelId::ALL.len()],
}

impl TearoutState {
    /// 某面板当前停靠状态。
    pub fn dock_of(&self, panel: PanelId) -> Dock {
        self.docks[panel as usize]
    }

    /// 某面板是否已分离。
    pub fn is_detached(&self, panel: PanelId) -> bool {
        self.dock_of(panel) == Dock::Detached
    }

    /// 某面板的拖回检测武装位。
    pub fn drag_back_armed(&self, panel: PanelId) -> bool {
        self.drag_back_armed[panel as usize]
    }

    /// 设置某面板的拖回检测武装位（子窗完整离开主窗后由子窗回调置位）。
    pub fn set_drag_back_armed(&mut self, panel: PanelId, armed: bool) {
        self.drag_back_armed[panel as usize] = armed;
    }

    /// 迁移某面板（走纯函数 [`dock_transition`]），返回迁移后的状态。
    ///
    /// 分离与回收都把武装位清零：分离后重新计武装（防出生重叠误合回），
    /// 回收后不残留旧武装。
    pub fn apply(&mut self, panel: PanelId, action: DockAction) -> Dock {
        let next = dock_transition(self.docks[panel as usize], action);
        self.docks[panel as usize] = next;
        self.drag_back_armed[panel as usize] = false;
        next
    }

    /// 当前已分离的面板列表。
    pub fn detached(&self) -> impl Iterator<Item = PanelId> + '_ {
        PanelId::ALL.into_iter().filter(|&p| self.is_detached(p))
    }
}

/// 拖动中的迁移判定结果（纯函数，便于单测）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DragOutcome {
    /// 继续拖：指针在主窗矩形内且仍按住。
    KeepDragging,
    /// 指针已松开：取消拖动，面板不动。
    Cancel,
    /// 指针按住且最新位置已出主窗矩形：分离该面板。
    Detach,
}

/// 拖出检测（纯函数）：主窗矩形 + 主键是否按住 + 指针最新位置 → 迁移判定。
///
/// 所选机制：**指针出窗**。按住面板加粗标签拖动（egui 自带 ~6px 拖动阈值，
/// 普通点击不触发），Windows 上 winit 对按住的鼠标做 capture，指针移出窗口后
/// 坐标仍持续上报并越出 `viewport_rect`；一旦越界即判定拖出。
/// 比拖动距离阈值更贴合「拖出主窗口边界」的定稿语义，也不会在窗内拖远时误分离。
pub fn drag_outcome(
    viewport_rect: egui::Rect,
    primary_down: bool,
    latest_pos: Option<egui::Pos2>,
) -> DragOutcome {
    if !primary_down {
        return DragOutcome::Cancel;
    }
    match latest_pos {
        Some(pos) if !viewport_rect.contains(pos) => DragOutcome::Detach,
        _ => DragOutcome::KeepDragging,
    }
}

/// 拖回（drag-back）判定结果（纯函数，便于单测）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DragBackOutcome {
    /// 保持分离：矩形信息不全，或尚未武装（含子窗出生即重叠的保护期）。
    StayDetached,
    /// 子窗已完整离开主窗矩形：武装拖回检测（重复武装是幂等的）。
    Arm,
    /// 已武装且子窗中心回到主窗矩形内：立即合回主窗原位。
    Reembed,
}

/// 拖回检测（纯函数）：主窗外接矩形 + 子窗外接矩形 + 武装状态 → 判定。
///
/// 能力边界（egui 0.38 源码核实）：跨 OS 窗口的指针手势 egui 感知不到
/// （[`egui::ViewportEvent`] 只有 `Close`），但每个 viewport 每帧都能从
/// `ViewportInfo::outer_rect`（屏幕坐标、ui 点）拿到自己的窗口矩形
/// （Windows 可用，Android/Wayland 恒 `None`），主窗又把自己的矩形每帧
/// 写进共享状态。于是「拖回」实现为**位置吸附**：子窗中心回到主窗矩形
/// 内即自动合回，真实手感与混合 DPI 跨屏的坐标误差由用户试用验收（A33）。
///
/// 武装位防误合回：子窗出生位置由系统决定、可能与主窗重叠，只有先完整
/// 离开过主窗矩形一次才武装；武装后仅当子窗中心进入主窗才触发，贴边
/// 停放（相交但中心在外）不会误合回。
pub fn drag_back_outcome(
    root_rect: Option<egui::Rect>,
    child_rect: Option<egui::Rect>,
    armed: bool,
) -> DragBackOutcome {
    let (Some(root), Some(child)) = (root_rect, child_rect) else {
        return DragBackOutcome::StayDetached;
    };
    if !root.intersects(child) {
        return DragBackOutcome::Arm;
    }
    if armed && root.contains(child.center()) {
        return DragBackOutcome::Reembed;
    }
    DragBackOutcome::StayDetached
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 全 Docked 的初始态。
    fn all_docked() -> TearoutState {
        TearoutState::default()
    }

    #[test]
    fn detach_then_reembed_round_trip() {
        let mut st = all_docked();
        assert_eq!(st.dock_of(PanelId::Tracks), Dock::Docked);

        // 分离：Docked → Detached
        assert_eq!(
            st.apply(PanelId::Tracks, DockAction::Detach),
            Dock::Detached
        );
        assert!(st.is_detached(PanelId::Tracks));
        // 其余面板不受影响
        assert!(!st.is_detached(PanelId::Stage));

        // 回收：Detached → Docked
        assert_eq!(st.apply(PanelId::Tracks, DockAction::Reembed), Dock::Docked);
        assert!(!st.is_detached(PanelId::Tracks));
        assert_eq!(st, all_docked());
    }

    #[test]
    fn repeated_detach_is_idempotent() {
        let mut st = all_docked();
        assert_eq!(st.apply(PanelId::Stage, DockAction::Detach), Dock::Detached);
        // 重复分离：仍是 Detached，不再迁移
        assert_eq!(st.apply(PanelId::Stage, DockAction::Detach), Dock::Detached);
        assert!(st.is_detached(PanelId::Stage));
    }

    #[test]
    fn repeated_reembed_is_idempotent() {
        let mut st = all_docked();
        // 没分离就回收：仍是 Docked（no-op）
        assert_eq!(
            st.apply(PanelId::Inspector, DockAction::Reembed),
            Dock::Docked
        );
        assert_eq!(st, all_docked());
    }

    #[test]
    fn panels_transition_independently_and_detach_is_listed() {
        let mut st = all_docked();
        for panel in PanelId::ALL {
            st.apply(panel, DockAction::Detach);
        }
        // 四区全部支持分离
        assert_eq!(st.detached().collect::<Vec<_>>(), PanelId::ALL.to_vec());

        // 回收其中一个，其余保持分离
        st.apply(PanelId::Timeline, DockAction::Reembed);
        let remaining = st.detached().collect::<Vec<_>>();
        assert_eq!(remaining.len(), 3);
        assert!(!remaining.contains(&PanelId::Timeline));
    }

    #[test]
    fn dock_transition_is_pure_and_non_mutating() {
        // 纯函数：不动任何共享状态，四种组合全部覆盖。
        assert_eq!(
            dock_transition(Dock::Docked, DockAction::Detach),
            Dock::Detached
        );
        assert_eq!(
            dock_transition(Dock::Detached, DockAction::Reembed),
            Dock::Docked
        );
        assert_eq!(
            dock_transition(Dock::Detached, DockAction::Detach),
            Dock::Detached
        );
        assert_eq!(
            dock_transition(Dock::Docked, DockAction::Reembed),
            Dock::Docked
        );
    }

    #[test]
    fn drag_outcome_matrix() {
        let rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1600.0, 900.0));
        let inside = egui::pos2(800.0, 450.0);
        let outside = egui::pos2(1650.0, 450.0);

        // 按住 + 出界 → 分离
        assert_eq!(drag_outcome(rect, true, Some(outside)), DragOutcome::Detach);
        // 按住 + 在窗内 → 继续拖
        assert_eq!(
            drag_outcome(rect, true, Some(inside)),
            DragOutcome::KeepDragging
        );
        // 松开 → 取消（无论位置）
        assert_eq!(
            drag_outcome(rect, false, Some(outside)),
            DragOutcome::Cancel
        );
        assert_eq!(drag_outcome(rect, false, None), DragOutcome::Cancel);
        // 按住但还没收到指针位置 → 继续拖
        assert_eq!(drag_outcome(rect, true, None), DragOutcome::KeepDragging);
    }

    /// 主窗 1600×900 @ (0,0)，与快照/kittest 的尺寸一致。
    fn root_rect() -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(1600.0, 900.0))
    }

    /// 指定位置的 340×420 子窗（音轨/检查器的默认子窗尺寸）。
    fn child_rect_at(x: f32, y: f32) -> egui::Rect {
        egui::Rect::from_min_size(egui::pos2(x, y), egui::vec2(340.0, 420.0))
    }

    #[test]
    fn drag_back_outcome_matrix() {
        // 任一矩形未知（kittest / Wayland 下 outer_rect 为 None）→ 保持分离，
        // 武装与否都不触发。
        assert_eq!(
            drag_back_outcome(None, Some(child_rect_at(0.0, 0.0)), true),
            DragBackOutcome::StayDetached
        );
        assert_eq!(
            drag_back_outcome(Some(root_rect()), None, true),
            DragBackOutcome::StayDetached
        );
        assert_eq!(
            drag_back_outcome(None, None, true),
            DragBackOutcome::StayDetached
        );

        // 子窗完整离开主窗 → 武装（已武装也保持武装，幂等）。
        assert_eq!(
            drag_back_outcome(Some(root_rect()), Some(child_rect_at(1700.0, 100.0)), false),
            DragBackOutcome::Arm
        );
        assert_eq!(
            drag_back_outcome(Some(root_rect()), Some(child_rect_at(1700.0, 100.0)), true),
            DragBackOutcome::Arm
        );

        // 出生即重叠且未武装 → 保护期，不合回。
        assert_eq!(
            drag_back_outcome(Some(root_rect()), Some(child_rect_at(100.0, 100.0)), false),
            DragBackOutcome::StayDetached
        );

        // 已武装 + 子窗中心回到主窗内 → 合回。
        assert_eq!(
            drag_back_outcome(Some(root_rect()), Some(child_rect_at(100.0, 100.0)), true),
            DragBackOutcome::Reembed
        );

        // 已武装但只贴边相交（中心在主窗外）→ 不合回，允许贴边停放。
        assert_eq!(
            drag_back_outcome(Some(root_rect()), Some(child_rect_at(1590.0, 100.0)), true),
            DragBackOutcome::StayDetached
        );

        // 已武装 + 子窗移到主窗上方更大偏移（负坐标方向）同样触发。
        assert_eq!(
            drag_back_outcome(Some(root_rect()), Some(child_rect_at(-100.0, -50.0)), true),
            DragBackOutcome::Reembed
        );
    }

    #[test]
    fn drag_back_full_flow_through_state_machine() {
        // 完整拖回生命周期走同一份 TearoutState：
        // 分离（武装清零）→ 出生重叠（保护期）→ 拖离（武装）→ 拖回（合回）。
        let root = root_rect();
        let mut st = TearoutState::default();
        st.apply(PanelId::Tracks, DockAction::Detach);
        assert!(!st.drag_back_armed(PanelId::Tracks), "分离后武装位应清零");

        // 子窗出生在主窗上方（系统级联放置）：保护期，保持分离。
        let outcome = drag_back_outcome(
            Some(root),
            Some(child_rect_at(100.0, 100.0)),
            st.drag_back_armed(PanelId::Tracks),
        );
        assert_eq!(outcome, DragBackOutcome::StayDetached);

        // 拖到主窗外：武装。
        let outcome = drag_back_outcome(
            Some(root),
            Some(child_rect_at(1700.0, 100.0)),
            st.drag_back_armed(PanelId::Tracks),
        );
        assert_eq!(outcome, DragBackOutcome::Arm);
        st.set_drag_back_armed(PanelId::Tracks, true);
        assert!(st.drag_back_armed(PanelId::Tracks));

        // 拖回主窗上方：合回。
        let outcome = drag_back_outcome(
            Some(root),
            Some(child_rect_at(100.0, 100.0)),
            st.drag_back_armed(PanelId::Tracks),
        );
        assert_eq!(outcome, DragBackOutcome::Reembed);
        assert_eq!(st.apply(PanelId::Tracks, DockAction::Reembed), Dock::Docked);
        assert!(!st.drag_back_armed(PanelId::Tracks), "回收后武装位不应残留");
        assert_eq!(st, TearoutState::default(), "回到全 Docked 初始态");
    }

    #[test]
    fn reembed_resets_stale_arm_and_detach_rearms_fresh() {
        // 上一次分离周期的武装位不得影响下一周期。
        let mut st = TearoutState::default();
        st.set_drag_back_armed(PanelId::Stage, true);
        st.apply(PanelId::Stage, DockAction::Detach);
        assert!(!st.drag_back_armed(PanelId::Stage));
        // 未武装时即使重叠也不触发（对应拖出后立即又拖回但未离开过的情形）。
        assert_eq!(
            st.apply(PanelId::Stage, DockAction::Detach),
            Dock::Detached,
            "重复分离仍是幂等 no-op"
        );
        st.set_drag_back_armed(PanelId::Stage, true);
        st.apply(PanelId::Stage, DockAction::Reembed);
        assert!(!st.drag_back_armed(PanelId::Stage));
    }
}
