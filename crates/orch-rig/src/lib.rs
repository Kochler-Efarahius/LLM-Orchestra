//! orch-rig：2D 骨骼——自研轻量格式：骨骼层级、插槽、附件图层、双骨 IK、
//! 绘制顺序切换；手指用「手型附件」切换。

// 占位引用：把声明的架构依赖边固定进代码，真实实现落地前保持依赖不悬空。
use orch_core as _;

/// 占位探针：确认 crate 已接入 workspace。
pub fn orch_rig_is_alive() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_is_alive() {
        assert!(orch_rig_is_alive());
    }
}
