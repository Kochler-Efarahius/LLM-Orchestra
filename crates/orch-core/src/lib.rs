//! orch-core：领域模型与时间轴——纯数据、无 IO，工程文件（.lorchestra）序列化
//! 与撤销命令都落在这一层。依赖图最底层，不依赖工作区内任何其他 crate。

/// 占位探针：确认 crate 已接入 workspace。
pub fn orch_core_is_alive() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_is_alive() {
        assert!(orch_core_is_alive());
    }
}
