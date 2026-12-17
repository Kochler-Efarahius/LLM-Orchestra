//! orch-conduct：指挥图示解算（含「转身看观众」状态），产出每帧姿势参数。

// 占位引用：把声明的架构依赖边固定进代码，真实实现落地前保持依赖不悬空。
use orch_core as _;

/// 占位探针：确认 crate 已接入 workspace。
pub fn orch_conduct_is_alive() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_is_alive() {
        assert!(orch_conduct_is_alive());
    }
}
