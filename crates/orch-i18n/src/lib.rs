//! orch-i18n：Fluent 语言包加载与翻译接口。
//!
//! 18 种语言的 `locales/<语言标签>/main.ftl` 在编译期经 [`include_str`] 内置
//! （桌面应用不依赖运行时资源路径）；对外提供 [`t`] / [`t_with`] 给 egui
//! 直接取文案。默认语言是简体中文（zh-Hans），任何语言缺键时回退到简中
//! 同键文案；两处都缺时原样返回键名，便于在界面上直接发现漏键。
//!
//! 回退实现：每个语言 bundle 先加本语言资源、再加简中资源——Fluent bundle
//! 对同键资源「先加者胜」，简中里多出来的键自然成为回退译文。

use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

use fluent::concurrent::FluentBundle;
use fluent::{FluentArgs, FluentResource, FluentValue};
use unic_langid::LanguageIdentifier;

/// 单条语言清单：`code` 是语言标签（同时是 `locales/` 下的目录名），
/// `endonym` 是该语言的自称（用该语言自己的文字书写，语言切换列表展示用）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LanguageInfo {
    /// 语言标签（BCP-47，与 `locales/` 目录名一致）。
    pub code: &'static str,
    /// 语言自称，如「English」「Français」。
    pub endonym: &'static str,
}

/// 18 种语言定稿清单（docs/decisions.md：简中默认；阿拉伯语 / 印地语 / 泰语
/// 随 cosmic-text 接入后再补）。清单顺序即设置窗语言列表的展示顺序。
pub const LANGUAGES: &[LanguageInfo] = &[
    LanguageInfo {
        code: "zh-Hans",
        endonym: "简体中文",
    },
    LanguageInfo {
        code: "zh-Hant",
        endonym: "繁體中文",
    },
    LanguageInfo {
        code: "en",
        endonym: "English",
    },
    LanguageInfo {
        code: "ru",
        endonym: "Русский",
    },
    LanguageInfo {
        code: "fr",
        endonym: "Français",
    },
    LanguageInfo {
        code: "de",
        endonym: "Deutsch",
    },
    LanguageInfo {
        code: "pt",
        endonym: "Português",
    },
    LanguageInfo {
        code: "es",
        endonym: "Español",
    },
    LanguageInfo {
        code: "ja",
        endonym: "日本語",
    },
    LanguageInfo {
        code: "ko",
        endonym: "한국어",
    },
    LanguageInfo {
        code: "id",
        endonym: "Bahasa Indonesia",
    },
    LanguageInfo {
        code: "vi",
        endonym: "Tiếng Việt",
    },
    LanguageInfo {
        code: "tr",
        endonym: "Türkçe",
    },
    LanguageInfo {
        code: "pl",
        endonym: "Polski",
    },
    LanguageInfo {
        code: "it",
        endonym: "Italiano",
    },
    LanguageInfo {
        code: "uk",
        endonym: "Українська",
    },
    LanguageInfo {
        code: "ro",
        endonym: "Română",
    },
    LanguageInfo {
        code: "nl",
        endonym: "Nederlands",
    },
];

/// 默认语言：简体中文（也是其他语言的缺键回退目标）。
pub const DEFAULT_LANGUAGE: &str = "zh-Hans";

/// (语言标签, 编译期内置的 FTL 源文)。顺序与 [`LANGUAGES`] 一致。
const LANG_FILES: &[(&str, &str)] = &[
    ("zh-Hans", include_str!("../../../locales/zh-Hans/main.ftl")),
    ("zh-Hant", include_str!("../../../locales/zh-Hant/main.ftl")),
    ("en", include_str!("../../../locales/en/main.ftl")),
    ("ru", include_str!("../../../locales/ru/main.ftl")),
    ("fr", include_str!("../../../locales/fr/main.ftl")),
    ("de", include_str!("../../../locales/de/main.ftl")),
    ("pt", include_str!("../../../locales/pt/main.ftl")),
    ("es", include_str!("../../../locales/es/main.ftl")),
    ("ja", include_str!("../../../locales/ja/main.ftl")),
    ("ko", include_str!("../../../locales/ko/main.ftl")),
    ("id", include_str!("../../../locales/id/main.ftl")),
    ("vi", include_str!("../../../locales/vi/main.ftl")),
    ("tr", include_str!("../../../locales/tr/main.ftl")),
    ("pl", include_str!("../../../locales/pl/main.ftl")),
    ("it", include_str!("../../../locales/it/main.ftl")),
    ("uk", include_str!("../../../locales/uk/main.ftl")),
    ("ro", include_str!("../../../locales/ro/main.ftl")),
    ("nl", include_str!("../../../locales/nl/main.ftl")),
];

/// 全部语言包的 Fluent bundle 集合；首次使用时惰性构建一次，之后只读。
type Bundle = FluentBundle<FluentResource>;

fn bundles() -> &'static HashMap<&'static str, Bundle> {
    static BUNDLES: OnceLock<HashMap<&'static str, Bundle>> = OnceLock::new();
    BUNDLES.get_or_init(|| {
        LANG_FILES
            .iter()
            .map(|&(code, source)| (code, build_bundle(code, source)))
            .collect()
    })
}

/// 构建一个语言 bundle：本语言资源在前（同键优先），简中资源在后（缺键回退）。
fn build_bundle(code: &str, source: &str) -> Bundle {
    let langid: LanguageIdentifier = code
        .parse()
        .expect("内置语言标签一定能解析为 LanguageIdentifier");
    let mut bundle = FluentBundle::new_concurrent(vec![langid]);
    // 关闭 BiDi 隔离符（U+2068/U+2069）：egui 不渲染这类控制字符，
    // 开着会在标签里混入缺字形方块。
    bundle.set_use_isolating(false);
    bundle
        .add_resource(parse_resource(source))
        .expect("同一个 .ftl 内不应有重复键（测试把关）");
    // 简中回退资源与语言资源必然大量同键：Fluent 按「先加者胜」忽略这些
    // 覆盖尝试，Err 里收集的正是这些预期内的冲突，直接丢弃。
    let _ = bundle.add_resource(parse_resource(zh_hans_source()));
    bundle
}

/// 解析 FTL；解析错误只跳过坏条目并返回可用资源（错误为零由测试断言）。
fn parse_resource(source: &str) -> FluentResource {
    match FluentResource::try_new(source.to_owned()) {
        Ok(resource) => resource,
        Err((resource, errors)) => {
            eprintln!("orch-i18n: FTL 解析错误（坏条目已跳过）: {errors:?}");
            resource
        }
    }
}

/// 简中 FTL 源文（回退资源；也在测试里充当键集合基准）。
fn zh_hans_source() -> &'static str {
    LANG_FILES
        .iter()
        .find(|(code, _)| *code == DEFAULT_LANGUAGE)
        .map_or("", |(_, source)| source)
}

/// 当前界面语言（只读全局；eframe 主窗与子窗口线程都要读）。
static CURRENT_LANGUAGE: RwLock<&'static str> = RwLock::new(DEFAULT_LANGUAGE);

/// 当前界面语言标签。
pub fn current_language() -> &'static str {
    *CURRENT_LANGUAGE
        .read()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// 切换界面语言；未知标签返回 false 且不改动当前语言。
pub fn set_language(code: &str) -> bool {
    let Some(info) = LANGUAGES.iter().find(|info| info.code == code) else {
        return false;
    };
    // 先把 bundle 建好，保证切换后的第一帧就能取到译文。
    let _ = bundles();
    *CURRENT_LANGUAGE
        .write()
        .unwrap_or_else(|poisoned| poisoned.into_inner()) = info.code;
    true
}

/// 语言标签 → 自称名（设置窗语言列表 / 顶栏「语言：…」展示用）。
pub fn language_endonym(code: &str) -> String {
    LANGUAGES
        .iter()
        .find(|info| info.code == code)
        .map_or_else(|| code.to_owned(), |info| info.endonym.to_owned())
}

/// 取当前语言的文案（无参键）。
pub fn t(key: &str) -> String {
    translate(current_language(), key, None).unwrap_or_else(|| key.to_owned())
}

/// 取当前语言文案的带参版本，如 `t_with("track-row-name", &[("n", 3i64.into())])`。
pub fn t_with(key: &str, args: &[(&str, FluentValue)]) -> String {
    let mut fluent_args = FluentArgs::new();
    for (name, value) in args {
        fluent_args.set(*name, value.clone());
    }
    translate(current_language(), key, Some(&fluent_args)).unwrap_or_else(|| key.to_owned())
}

/// 在指定语言里解析一条文案；键不存在或无值时返回 None。
fn translate(lang: &str, key: &str, args: Option<&FluentArgs>) -> Option<String> {
    let bundle = bundles().get(lang)?;
    let message = bundle.get_message(key)?;
    let pattern = message.value()?;
    let mut errors = Vec::new();
    let formatted = bundle.format_pattern(pattern, args, &mut errors);
    if !errors.is_empty() {
        eprintln!("orch-i18n: 解析 {lang} 的 {key} 出现 resolver 错误: {errors:?}");
    }
    Some(formatted.into_owned())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::fs;
    use std::path::{Path, PathBuf};
    use std::sync::{Mutex, MutexGuard};

    use fluent_syntax::ast::Entry;

    use super::*;

    /// 动过全局当前语言的测试要独占运行，避免和读默认语言的测试互踩。
    static GLOBAL_GUARD: Mutex<()> = Mutex::new(());

    fn lock_global() -> MutexGuard<'static, ()> {
        GLOBAL_GUARD
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// 解析一段 FTL，返回全部 message id（不含注释；语言包禁用 term）。
    fn ftl_message_ids(source: &'static str) -> Vec<&'static str> {
        let ast = fluent_syntax::parser::parse(source).expect("FTL 顶层解析应成功");
        ast.body
            .iter()
            .filter_map(|entry| match entry {
                Entry::Message(message) => Some(message.id.name),
                Entry::Term(_) => panic!("语言包不应使用 term"),
                _ => None,
            })
            .collect()
    }

    /// 验收 (a)：18 包键集合一致（以 zh-Hans 为基准逐包比对）。
    #[test]
    fn all_18_packages_share_the_same_key_set() {
        assert_eq!(LANGUAGES.len(), 18);
        assert_eq!(LANG_FILES.len(), 18);
        for info in LANGUAGES {
            assert!(
                LANG_FILES.iter().any(|(code, _)| *code == info.code),
                "{} 缺少内置 .ftl",
                info.code
            );
        }
        let zh_ids: BTreeSet<&str> = ftl_message_ids(zh_hans_source()).into_iter().collect();
        assert!(!zh_ids.is_empty(), "zh-Hans 不应是空包");
        for &(code, source) in LANG_FILES {
            let ids: BTreeSet<&str> = ftl_message_ids(source).into_iter().collect();
            let missing: Vec<_> = zh_ids.difference(&ids).collect();
            let extra: Vec<_> = ids.difference(&zh_ids).collect();
            assert!(
                missing.is_empty() && extra.is_empty(),
                "{code} 与 zh-Hans 键集合不一致；缺 {missing:?}，多 {extra:?}"
            );
        }
    }

    /// 每条 message 都要有非空 value（空值等于缺键，回退会掩盖漏译）。
    #[test]
    fn every_message_has_a_non_empty_value() {
        for &(code, source) in LANG_FILES {
            let ast = fluent_syntax::parser::parse(source).expect("FTL 顶层解析应成功");
            for entry in &ast.body {
                let Entry::Message(message) = entry else {
                    continue;
                };
                let Some(value) = message.value.as_ref() else {
                    panic!("{code} 的 {} 没有 value", message.id.name);
                };
                assert!(
                    !value.elements.is_empty(),
                    "{code} 的 {} 是空文案",
                    message.id.name
                );
            }
        }
    }

    /// 验收 (b)：每包经 Fluent 解析无 error。
    #[test]
    fn every_package_parses_without_errors() {
        for &(code, source) in LANG_FILES {
            assert!(
                FluentResource::try_new(source.to_owned()).is_ok(),
                "{code}/main.ftl 存在 Fluent 解析错误"
            );
        }
    }

    /// 验收 (c)：默认语言是简体中文，默认文案可直取。
    #[test]
    fn default_language_is_simplified_chinese() {
        let _guard = lock_global();
        assert_eq!(DEFAULT_LANGUAGE, "zh-Hans");
        assert_eq!(current_language(), "zh-Hans");
        assert_eq!(t("app-name"), "大语言模型交响乐团");
        assert_eq!(t("settings-title"), "设置");
        assert_eq!(t_with("track-row-name", &[("n", 2i64.into())]), "音轨 2");
        assert_eq!(
            t_with("status-language", &[("lang", "English".into())]),
            "语言：English"
        );
    }

    /// set_language 切换生效、未知标签被拒、可切回默认。
    #[test]
    fn set_language_switches_and_rejects_unknown() {
        let _guard = lock_global();
        assert!(set_language("de"));
        assert_eq!(current_language(), "de");
        assert_eq!(t("btn-topbar-settings"), "Einstellungen");
        assert!(!set_language("xx-YY"));
        assert_eq!(current_language(), "de", "未知标签不应改动当前语言");
        assert!(set_language(DEFAULT_LANGUAGE));
        assert_eq!(current_language(), DEFAULT_LANGUAGE);
    }

    /// 缺键回退：本语言缺的键落回简中译文（用合成资源验证「先加者胜」）。
    #[test]
    fn missing_keys_fall_back_to_simplified_chinese() {
        let langid: LanguageIdentifier = "en".parse().unwrap();
        let mut bundle = FluentBundle::new_concurrent(vec![langid]);
        bundle.set_use_isolating(false);
        let target = FluentResource::try_new("only-target = hello".to_owned()).unwrap();
        let fallback =
            FluentResource::try_new("only-target = 你好\nonly-zh = 中文".to_owned()).unwrap();
        bundle.add_resource(target).unwrap();
        let _ = bundle.add_resource(fallback); // 同键冲突按预期被忽略

        let mut errors = Vec::new();
        let hello = bundle.get_message("only-target").unwrap();
        assert_eq!(
            bundle.format_pattern(hello.value().unwrap(), None, &mut errors),
            "hello"
        );
        let zh_only = bundle.get_message("only-zh").unwrap();
        assert_eq!(
            bundle.format_pattern(zh_only.value().unwrap(), None, &mut errors),
            "中文"
        );
    }

    /// 全 18 bundle 能解析全部键：以 zh 的键集为基准逐语言走一遍 translate。
    #[test]
    fn every_language_resolves_every_key() {
        let ids = ftl_message_ids(zh_hans_source());
        for &(code, _) in LANG_FILES {
            for id in &ids {
                assert!(translate(code, id, None).is_some(), "{code} 解析 {id} 失败");
            }
        }
    }

    /// 自称名查询与语言清单一致。
    #[test]
    fn endonym_lookup_matches_language_list() {
        assert_eq!(language_endonym("en"), "English");
        assert_eq!(language_endonym("zh-Hans"), "简体中文");
    }

    /// 从一段 Rust 源码里提取全部翻译键字面量：识别非标识符前缀的
    /// `t(“…”)` 与 `t_with(“…”)` 两种调用形态（`(` 与引号之间允许换行
    /// 缩进，键名必须是普通字符串字面量）。
    ///
    /// 手写扫描器而非正则 crate：模式足够简单，不为此引新依赖。注释里的
    /// 示例若恰好引用真实键也会被扫到（如本文件 doc 注释），它们引用的
    /// 都是真实键，不影响判定；键名含转义时按转义对整体跳过。
    fn extract_translation_keys(source: &str) -> Vec<String> {
        fn is_ident_byte(byte: u8) -> bool {
            byte.is_ascii_alphanumeric() || byte == b'_'
        }
        let bytes = source.as_bytes();
        let mut keys = Vec::new();
        let mut i = 0usize;
        while i < bytes.len() {
            // 只在 't'（ASCII 字节，必为字符边界）处尝试匹配，避免在
            // 多字节字符（中文注释等）中间按字节切字符串导致 panic。
            if bytes[i] == b't' && (i == 0 || !is_ident_byte(bytes[i - 1])) {
                let rest = &source[i..];
                // 用 concat! 拼出调用形态：源码里不能出现连续的调用字面，
                // 否则本扫描器会匹配到自己的模式表（提取出假键）。
                let prefix = [concat!("t", "_with("), concat!("t", "(")]
                    .into_iter()
                    .find(|&candidate| rest.starts_with(candidate));
                if let Some(prefix) = prefix {
                    let raw = &source[i + prefix.len()..];
                    let trimmed = raw.trim_start(); // 容忍括号后换行缩进
                    if let Some(content) = trimmed.strip_prefix('"') {
                        let mut key = String::new();
                        let mut chars = content.char_indices();
                        let mut close = None;
                        while let Some((offset, ch)) = chars.next() {
                            match ch {
                                '\\' => {
                                    chars.next(); // 转义对整体跳过
                                }
                                '"' => {
                                    close = Some(offset);
                                    break;
                                }
                                other => key.push(other),
                            }
                        }
                        if let Some(offset) = close {
                            keys.push(key);
                            let ws = raw.len() - trimmed.len();
                            // 跳过前缀 + 空白 + 开引号 + 键内容 + 闭引号。
                            i += prefix.len() + ws + 1 + offset + 1;
                            continue;
                        }
                    }
                    // 形态不符（变量键名、没闭合等）：跳过这个调用点继续扫。
                    i += prefix.len();
                    continue;
                }
            }
            i += 1;
        }
        keys
    }

    /// 递归收集目录下的 .rs 文件（跳过构建产物 target）。
    fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(dir).expect("读 crates/ 目录应成功") {
            let path = entry.expect("读目录项应成功").path();
            if path.is_dir() {
                if path.file_name().is_some_and(|name| name == "target") {
                    continue;
                }
                collect_rs_files(&path, out);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                out.push(path);
            }
        }
    }

    /// 防回归：crates/ 下所有 .rs 源文件里引用的翻译键必须存在于简中语言包。
    ///
    /// 背景：视图层只写键名，`t()` 对缺失键原样返回键名——一旦视图引用了
    /// 语言包里不存在的键，键名字面量会被直接画到界面上（设置窗曾因此渲染
    /// 出 settings-section-theme）。本测试扫描全部调用点兜住这类缺键。
    #[test]
    fn every_referenced_key_exists_in_zh_hans() {
        let crates_dir = Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .expect("CARGO_MANIFEST_DIR 应形如 …/crates/orch-i18n")
            .join("crates");
        assert!(
            crates_dir.is_dir(),
            "crates/ 目录应存在：{}",
            crates_dir.display()
        );

        let zh_keys: BTreeSet<&str> = ftl_message_ids(zh_hans_source()).into_iter().collect();
        let mut files = Vec::new();
        collect_rs_files(&crates_dir, &mut files);
        assert!(files.len() >= 13, "扫描到的源文件过少：{}", files.len());

        let mut referenced = 0usize;
        for path in &files {
            let source = fs::read_to_string(path)
                .unwrap_or_else(|err| panic!("读取失败 {}: {err}", path.display()));
            for key in extract_translation_keys(&source) {
                assert!(
                    zh_keys.contains(key.as_str()),
                    "{} 引用的键 {key:?} 不在 zh-Hans 语言包里",
                    path.display()
                );
                referenced += 1;
            }
        }
        // 扫描器或目录失效时这里会掉下去（当前视图层真实调用约 70 处）。
        assert!(
            referenced >= 50,
            "提取到的键调用过少（{referenced}），扫描器可能失效"
        );
    }
}
