//! orch-export：帧流 → 视频，导出 ProRes 4444 / PNG 序列 / WebM / qtrle。

// 占位引用：把声明的架构依赖边固定进代码，真实实现落地前保持依赖不悬空。
use orch_core as _;
use orch_render as _;

/// 占位探针：确认 crate 已接入 workspace。
pub fn orch_export_is_alive() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_is_alive() {
        assert!(orch_export_is_alive());
    }
}
