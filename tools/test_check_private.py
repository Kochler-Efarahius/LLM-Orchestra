#!/usr/bin/env python3
"""tools/check_private.py 的自测：规则纯函数 + CLI 端到端。

端到端一律用 tempfile.TemporaryDirectory 建临时树，不在仓库内留任何临时文件。
"""
import sys

sys.dont_write_bytecode = True  # 不在 tools/ 里生成 __pycache__

import contextlib
import io
import os
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

import check_private as cp


def make_file(root: Path, rel: str, data, binary: bool = False) -> Path:
    path = root / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    if binary:
        path.write_bytes(data)
    else:
        path.write_text(data, encoding="utf-8")
    return path


class RuleFunctionTests(unittest.TestCase):
    """规则纯函数 check_rules(路径, 内容) → 违规原因列表，不碰文件系统。"""

    def assert_flagged(self, rel, content="", needle=None, count=None):
        reasons = cp.check_rules(rel, content)
        self.assertTrue(reasons, f"应判定为违规：{rel!r}")
        if needle is not None:
            self.assertTrue(any(needle in reason for reason in reasons),
                            f"原因里应含 {needle!r}：{reasons}")
        if count is not None:
            self.assertEqual(len(reasons), count, f"应有 {count} 条原因：{reasons}")

    def assert_clean(self, rel, content=""):
        self.assertEqual(cp.check_rules(rel, content), [], f"应放行：{rel!r}")

    # —— 违规样例 ——
    def test_00plan_dir(self):
        self.assert_flagged("00_plan/PLAN.md", count=1, needle="00_plan")

    def test_local_dir(self):
        self.assert_flagged("local/notes.md", count=1, needle="local")

    def test_local_subdir(self):
        self.assert_flagged("local/export/take01.md", count=1, needle="local")

    def test_audio_video_ext_mid(self):
        self.assert_flagged("assets/bgm/theme.mid", count=1, needle="音视频")

    def test_audio_video_ext_uppercase(self):
        self.assert_flagged("assets/VOICE.MP3", count=1, needle=".mp3")

    def test_path_username(self):
        self.assert_flagged("C:/Users/Ktu67/tmp/README.md", count=1, needle="Ktu67")

    def test_content_users_path(self):
        # 纯函数对传入的全部内容判定；CLI 现按全文（≤2 MB）喂入，中间行泄漏同样拦截
        self.assert_flagged(
            "docs/tech.md",
            "第一行正常\n第二行含 C:\\Users\\Ktu67 泄漏",
            needle="泄漏",
        )

    def test_d_desktop_in_content(self):
        self.assert_flagged("notes.md", "备份放在 D:\\桌面\\个人", needle="D:\\桌面")

    # —— 正常样例 ——
    def test_clean_docs_md(self):
        self.assert_clean("docs/tech.md", "# 技术方案\n普通说明文字")

    def test_clean_rust_source(self):
        self.assert_clean("crates/orch-core/src/lib.rs", "pub struct Timeline;")

    def test_clean_font(self):
        self.assert_clean("assets/fonts/NotoSansSC-Regular.ttf")

    def test_clean_png(self):
        self.assert_clean("assets/packs/gpt-dragon/stand.png")

    def test_ext_taken_from_filename_not_dirname(self):
        self.assert_clean("dir.mp3/readme.txt")

    def test_clean_dotfile(self):
        self.assert_clean(".gitignore")


class CliTests(unittest.TestCase):
    """端到端：tempfile 临时树 + 直接调用 main()（不经过 subprocess）。"""

    def run_main(self, argv, repo_root=None):
        out, err = io.StringIO(), io.StringIO()
        with contextlib.redirect_stdout(out), contextlib.redirect_stderr(err):
            code = cp.main(list(argv), repo_root=repo_root)
        return code, out.getvalue(), err.getvalue()

    def test_clean_tree_exit_0(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            make_file(root, "docs/spec.md", "# 规格\n正文没有个人数据")
            make_file(root, "crates/orch-core/src/lib.rs", "pub struct Note;")
            make_file(root, "assets/fonts/font.ttf", b"\x00\x01\x00\x00font", binary=True)
            make_file(root, "assets/packs/x/idle.png", b"\x89PNG\r\n\x1a\nfake", binary=True)
            # CLI 的相对路径按当前目录解析，测试统一传绝对路径，避开对 cwd 的依赖
            code, out, err = self.run_main(
                [str(root / "docs"), str(root / "crates"), str(root / "assets")],
                repo_root=root,
            )
            self.assertEqual(code, 0)
            self.assertEqual(err, "")
            self.assertIn("通过", out)
            self.assertIn("4 个文件", out)

    def test_violations_exit_1_and_output(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            make_file(root, "local/secret.md", "私人笔记")
            make_file(root, "assets/bgm/theme.mid", b"MThd\x00", binary=True)
            make_file(root, "docs/leak.md", "缓存目录 C:\\Users\\Ktu67\\AppData\\Local\n第二行")
            code, out, err = self.run_main(
                [str(root / "local"), str(root / "assets"), str(root / "docs")],
                repo_root=root,
            )
            self.assertEqual(code, 1)
            self.assertIn("local/secret.md →", out)
            self.assertIn("assets/bgm/theme.mid →", out)
            self.assertIn("docs/leak.md →", out)
            self.assertIn("泄漏", out)
            self.assertIn("提交被拦截", out)

    def test_single_file_targets(self):
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            make_file(root, "docs/ok.md", "干净内容")
            make_file(root, "local/bad.md", "私人")
            code, out, _ = self.run_main([str(root / "docs" / "ok.md")], repo_root=root)
            self.assertEqual(code, 0)
            code, out, _ = self.run_main([str(root / "local" / "bad.md")], repo_root=root)
            self.assertEqual(code, 1)
            self.assertIn("local/bad.md →", out)

    def test_missing_path_warns_and_passes(self):
        with tempfile.TemporaryDirectory() as td:
            code, out, err = self.run_main([str(Path(td) / "ghost" / "missing.md")],
                                           repo_root=Path(td))
            self.assertEqual(code, 0)
            self.assertIn("路径不存在", err)
            self.assertIn("0 个文件", out)

    def test_staged_and_path_conflict_is_usage_error(self):
        err = io.StringIO()
        with contextlib.redirect_stderr(err):
            with self.assertRaises(SystemExit) as caught:
                cp.main(["--staged", "docs/x.md"])
        self.assertEqual(caught.exception.code, 2)
        self.assertIn("二选一", err.getvalue())

    def test_staged_without_repo_returns_2(self):
        with tempfile.TemporaryDirectory() as td:
            code, out, err = self.run_main(["--staged"], repo_root=Path(td))
            self.assertEqual(code, 2)
            self.assertTrue(err.strip())

    def test_repo_root_discovered_by_walking_up(self):
        orig = os.getcwd()
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            (root / ".git").mkdir()  # 伪装仓库根
            make_file(root, "docs/ok.md", "干净")
            make_file(root, "local/bad.md", "私人")
            os.chdir(root / "docs")
            try:
                code_ok, out_ok, _ = self.run_main(["ok.md"])  # repo_root=None → 向上找 .git
                code_bad, out_bad, _ = self.run_main(["../local/bad.md"])
            finally:
                os.chdir(orig)
            self.assertEqual(code_ok, 0)
            self.assertIn("1 个文件", out_ok)
            self.assertEqual(code_bad, 1)
            self.assertIn("local/bad.md →", out_bad)

    def test_leak_on_middle_line_flagged(self):
        # 全文读取：泄漏在中间行也必须报
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            make_file(root, "docs/mid.md", "首行干净\n中间行含 C:\\Users\\Ktu67 泄漏\n尾行")
            code, out, _ = self.run_main([str(root / "docs" / "mid.md")], repo_root=root)
            self.assertEqual(code, 1)
            self.assertIn("docs/mid.md →", out)
            self.assertIn("泄漏", out)

    def test_binary_file_skips_content_check(self):
        # 非 UTF-8 字节 → 视为二进制，跳过内容检查；路径正常则放行
        # （内容里故意塞入敏感串，证明内容检查确实被跳过）
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            make_file(root, "assets/sfx/boom.bin",
                      b"\xff\xfe\x00\x01C:\\Users\\Ktu67\xff\xfe", binary=True)
            code, out, err = self.run_main(
                [str(root / "assets" / "sfx" / "boom.bin")], repo_root=root)
            self.assertEqual(code, 0)
            self.assertEqual(err, "")
            self.assertIn("通过", out)

    def test_oversize_leak_beyond_2mb_cutoff_passes(self):
        # 超过 2 MB 的文件：泄漏在截断区外（2 MB 之后）→ 不检查，放行
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            leak = ("see C:\\Users\\Ktu67\n").encode("utf-8")
            data = b"a" * (cp.CONTENT_SCAN_LIMIT + 1024) + leak
            make_file(root, "docs/huge.md", data, binary=True)
            code, out, _ = self.run_main([str(root / "docs" / "huge.md")], repo_root=root)
            self.assertEqual(code, 0)
            self.assertIn("通过", out)

    def test_oversize_leak_within_2mb_flagged(self):
        # 超过 2 MB 的文件：泄漏在截断区内（2 MB 之前）→ 仍要报
        with tempfile.TemporaryDirectory() as td:
            root = Path(td)
            leak = ("see C:\\Users\\Ktu67\n").encode("utf-8")
            data = b"a" * (cp.CONTENT_SCAN_LIMIT - 1024) + leak + b"b" * 4096
            make_file(root, "docs/huge2.md", data, binary=True)
            code, out, _ = self.run_main([str(root / "docs" / "huge2.md")], repo_root=root)
            self.assertEqual(code, 1)
            self.assertIn("docs/huge2.md →", out)
            self.assertIn("泄漏", out)


if __name__ == "__main__":
    unittest.main()
