//! orch-seating：席位布局（自动 + 手动覆盖；横竖排布），按交响乐团 / 室内乐队
//! 的现实站位安排席位。

// 占位引用：把声明的架构依赖边固定进代码，真实实现落地前保持依赖不悬空。
use orch_core as _;

/// 占位探针：确认 crate 已接入 workspace。
pub fn orch_seating_is_alive() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_is_alive() {
        assert!(orch_seating_is_alive());
    }
}
