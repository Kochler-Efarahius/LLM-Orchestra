//! orch-scene：场景图（角色 + 乐器 + 椅子 + 谱架 + 舞台模板）+ 两种构图。

// 占位引用：把声明的架构依赖边固定进代码，真实实现落地前保持依赖不悬空。
use orch_core as _;
use orch_seating as _;

/// 占位探针：确认 crate 已接入 workspace。
pub fn orch_scene_is_alive() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_is_alive() {
        assert!(orch_scene_is_alive());
    }
}
