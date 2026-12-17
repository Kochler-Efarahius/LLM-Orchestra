#!/usr/bin/env python3
"""check_private —— 提交前隐私检查（PLAN.md 第 7 节「个人数据」防线）。

第一道防线是 .gitignore（忽略 /00_plan/、/local/ 等），本工具是第二道：
提交前、CI 里再拦一遍。依据 PLAN.md 第 254 行：拦截 00_plan/、local/、
音视频文件、含用户名的绝对路径。

用法：
    python tools/check_private.py <路径...>    检查指定文件或目录（目录递归）
    python tools/check_private.py --staged     检查 git 暂存区里的文件列表

判定口径：对每个待查文件的「相对仓库路径」与「文件内容」检查下列规则；
内容按 UTF-8 解码（失败视为二进制，跳过内容检查），单文件最多读前 2 MB：
    1. 路径位于 00_plan/ 或 local/（含子目录）
    2. 音视频文件扩展名（图片与字体不算）
    3. 路径或内容含 Ktu67 / C:\\Users\\ / C:/Users/ / D:\\桌面 / D:/桌面

退出码：0 = 干净；1 = 有违规；2 = 用法错误或 git 调用失败。
"""
from __future__ import annotations

import argparse
import codecs
import subprocess
import sys
from pathlib import Path

# 规则 1：个人数据目录（PLAN 第 238-239 行：00_plan 与 local 不进仓库）
PRIVATE_DIR_NAMES = ("00_plan", "local")

# 规则 2：音视频文件扩展名（PLAN「音视频文件」口径；图片与字体不算）
AUDIO_VIDEO_EXTS = frozenset((
    ".3gp", ".aac", ".aif", ".aiff", ".amr", ".avi", ".flac", ".m4a", ".m4v",
    ".mid", ".midi", ".mkv", ".mov", ".mp3", ".mp4", ".mpg", ".mpeg", ".oga",
    ".ogg", ".opus", ".wav", ".webm", ".wma", ".wmv",
))

# 规则 3：用户名与个人目录泄漏（防止绝对路径写进文档 / 代码）
SENSITIVE_NEEDLES = ("Ktu67", "C:\\Users\\", "C:/Users/", "D:\\桌面", "D:/桌面")

# 单文件内容检查上限：只读前 2 MB，截断区外不检查（防超大文件拖慢）
CONTENT_SCAN_LIMIT = 2 * 1024 * 1024


def check_rules(rel_path: str, content: str) -> list[str]:
    """纯函数：待查路径字符串 + 内容字符串 → 违规原因列表（不碰文件系统）。

    content 由调用方裁剪（CLI 只传文件首行），传入多少就检查多少。
    """
    reasons: list[str] = []
    parts = rel_path.replace("\\", "/").split("/")

    for dir_name in PRIVATE_DIR_NAMES:
        if dir_name in parts:
            reasons.append(f"路径位于 {dir_name}/ 下（个人数据目录，不进仓库）")
            break

    name = parts[-1]
    dot = name.rfind(".")
    ext = name[dot:].lower() if dot > 0 else ""
    if ext in AUDIO_VIDEO_EXTS:
        reasons.append(f"音视频文件（{ext}）不进仓库")

    hits = [needle for needle in SENSITIVE_NEEDLES
            if needle in rel_path or needle in content]
    if hits:
        reasons.append("路径或内容含用户名/个人目录泄漏：" + "、".join(hits))

    return reasons


def find_repo_root(start: Path) -> Path | None:
    """从 start 逐级向上找 .git，找不到返回 None。"""
    for candidate in (start, *start.parents):
        if (candidate / ".git").exists():
            return candidate
    return None


def rel_to_base(path: Path, base: Path | None) -> str:
    """相对仓库路径；不在仓库内时退回相对当前目录，再退回绝对路径。"""
    resolved = path.resolve()
    for candidate in (base, Path.cwd()):
        if candidate is None:
            continue
        try:
            return resolved.relative_to(Path(candidate).resolve()).as_posix()
        except ValueError:
            continue
    return resolved.as_posix()


def read_text_for_check(path: Path) -> str:
    """读文件内容供泄漏检查：UTF-8 全文，最多前 CONTENT_SCAN_LIMIT 字节。

    - 解码失败（二进制文件）→ 返回空串，即跳过内容检查，只做路径 / 扩展名检查
    - 用增量解码器：截断正好切在多字节字符中间时不会误判为二进制
    - 读不到（如暂存区里已被删除的文件）→ 返回空串
    """
    try:
        with path.open("rb") as fh:
            raw = fh.read(CONTENT_SCAN_LIMIT)
    except OSError:
        return ""
    decoder = codecs.getincrementaldecoder("utf-8")(errors="strict")
    try:
        return decoder.decode(raw)
    except UnicodeDecodeError:
        return ""


def collect_entries(paths: list[str], base: Path | None) -> list[tuple[str, Path]]:
    """把命令行路径展开成 (相对路径, 文件) 列表；目录递归，跳过 .git 与不存在的路径。"""
    entries: list[tuple[str, Path]] = []
    seen: set[str] = set()

    def add(path: Path) -> None:
        if ".git" in path.parts:
            return
        key = str(path.resolve())
        if key in seen:
            return
        seen.add(key)
        entries.append((rel_to_base(path, base), path))

    for raw in paths:
        target = Path(raw)
        if target.is_dir():
            for child in sorted(target.rglob("*")):
                if child.is_file():
                    add(child)
        elif target.exists():
            add(target)
        else:
            print(f"check_private：路径不存在，跳过：{raw}", file=sys.stderr)
    return entries


def git_staged_names(repo_root: Path) -> list[str] | None:
    """取暂存文件名列表（git diff --cached --name-only）；失败返回 None。"""
    cmd = ["git", "-c", "core.quotepath=false", "diff", "--cached", "--name-only"]
    try:
        proc = subprocess.run(cmd, cwd=str(repo_root), capture_output=True)
    except OSError as exc:
        print(f"check_private：无法调用 git：{exc}", file=sys.stderr)
        return None
    if proc.returncode != 0:
        detail = proc.stderr.decode("utf-8", errors="replace").strip()
        print(f"check_private：git diff --cached 失败：{detail}", file=sys.stderr)
        return None
    return proc.stdout.decode("utf-8", errors="replace").splitlines()


def main(argv: list[str] | None = None, repo_root: str | Path | None = None) -> int:
    for stream in (sys.stdout, sys.stderr):
        try:
            stream.reconfigure(encoding="utf-8", errors="replace")
        except (AttributeError, OSError, ValueError):
            pass

    parser = argparse.ArgumentParser(
        prog="tools/check_private.py",
        description="提交前隐私检查（第二道防线，第一道是 .gitignore）",
    )
    parser.add_argument("--staged", action="store_true",
                        help="检查 git 暂存区文件（git diff --cached --name-only）")
    parser.add_argument("paths", nargs="*", metavar="路径",
                        help="待查文件或目录（目录递归；与 --staged 二选一）")
    args = parser.parse_args(argv)

    if args.staged and args.paths:
        parser.error("--staged 与显式路径只能二选一")
    if not args.staged and not args.paths:
        parser.error("需要 --staged，或至少给出一个待查路径")

    base = Path(repo_root) if repo_root is not None else find_repo_root(Path.cwd())

    if args.staged:
        if base is None:
            print("check_private：--staged 需要在 git 仓库内运行（未找到 .git）。",
                  file=sys.stderr)
            return 2
        names = git_staged_names(base)
        if names is None:
            return 2
        if not names:
            print("check_private：通过，暂存区没有待提交文件。")
            return 0
        entries = [(name.replace("\\", "/"), base / name) for name in names]
    else:
        entries = collect_entries(args.paths, base)

    checked = 0
    violations = 0
    for rel, path in entries:
        if ".git" in path.parts:
            continue
        checked += 1
        for reason in check_rules(rel, read_text_for_check(path)):
            violations += 1
            print(f"{rel} → {reason}")

    if violations:
        print(f"check_private：发现 {violations} 处个人数据风险"
              f"（检查了 {checked} 个文件），提交被拦截。")
        return 1
    print(f"check_private：通过，检查了 {checked} 个文件，未发现个人数据。")
    return 0


if __name__ == "__main__":
    sys.exit(main())
