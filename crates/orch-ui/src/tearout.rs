//! 面板 tear-out（拖出为独立子窗口，A35）的状态机与拖出判定。
//!
//! 停靠状态迁移与「指针出窗即分离」的判定都抽成纯函数，便于单测；
//! egui/eframe 的接线在 [`crate::app`] 与 [`crate::viewports`]。

use eframe::egui;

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

    /// 面板区标题（加粗标签用，文案集中在 placeholders）。
    pub fn title(self) -> &'static str {
        match self {
            PanelId::Tracks => crate::placeholders::TRACKS_TITLE,
            PanelId::Inspector => crate::placeholders::INSPECTOR_TITLE,
            PanelId::Stage => crate::placeholders::STAGE_TITLE,
            PanelId::Timeline => crate::placeholders::TIMELINE_TITLE,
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

    /// 迁移某面板（走纯函数 [`dock_transition`]），返回迁移后的状态。
    pub fn apply(&mut self, panel: PanelId, action: DockAction) -> Dock {
        let next = dock_transition(self.docks[panel as usize], action);
        self.docks[panel as usize] = next;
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
}
