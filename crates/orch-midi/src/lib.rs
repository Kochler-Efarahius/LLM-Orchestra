//! orch-midi：MIDI 解析（.mid 类型 0 / 1）→ 音符事件；声部轨配对；读取拍号 / 速度。

// 占位引用：把声明的架构依赖边固定进代码，真实实现落地前保持依赖不悬空。
use orch_core as _;

/// 占位探针：确认 crate 已接入 workspace。
pub fn orch_midi_is_alive() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_is_alive() {
        assert!(orch_midi_is_alive());
    }
}
