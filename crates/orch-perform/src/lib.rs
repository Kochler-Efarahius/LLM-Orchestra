//! orch-perform：乐器演奏映射（乐器注册接口）+ 表情与服装规则，产出每帧姿势参数。

// 占位引用：把声明的架构依赖边固定进代码，真实实现落地前保持依赖不悬空。
use orch_core as _;

/// 占位探针：确认 crate 已接入 workspace。
pub fn orch_perform_is_alive() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_is_alive() {
        assert!(orch_perform_is_alive());
    }
}
