//! orch-i18n：加载语言包（Fluent .ftl，编译期内置 + 运行时可加载社区语言包），
//! 提供翻译接口；软件显示名也是语言包里的一个键。

/// 占位探针：确认 crate 已接入 workspace。
pub fn orch_i18n_is_alive() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn probe_is_alive() {
        assert!(orch_i18n_is_alive());
    }
}
