//! orch-app：入口、配置、错误处理——把各 crate 装配成可执行程序。

// 占位引用：把声明的架构依赖边固定进代码，真实实现落地前保持依赖不悬空。
use orch_audio as _;
use orch_core as _;
use orch_export as _;
use orch_midi as _;
use orch_ui as _;

/// 占位探针：确认 crate 已接入 workspace。
pub fn orch_app_is_alive() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_is_alive() {
        assert!(orch_app_is_alive());
    }
}
