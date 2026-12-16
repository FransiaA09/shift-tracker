#!/usr/bin/env python3
"""PreToolUse guard for the shift-tracker project (rule 8: no secrets).

Reads the hook JSON from stdin. Blocks (exit 2, reason on stderr):
  * Write/Edit/MultiEdit/NotebookEdit whose content holds a key-shaped string,
    or that targets a .env* file;
  * Bash commands that contain a key-shaped string, force-push, or recursive rm;
  * `git commit` while the staged diff holds a key-shaped string.
Scans every string inside tool_input, so it does not depend on exact field names.
Standard library only; run with `python3 -I`.
"""
import json
import os
import re
import subprocess
import sys

SECRET_PATTERNS = [
    ("private key block", re.compile(r"-----BEGIN (?:RSA |EC |DSA |OPENSSH |PGP |ENCRYPTED )?PRIVATE KEY-----")),
    ("AWS access key id", re.compile(r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b")),
    ("GitHub token", re.compile(r"\b(?:gh[pousr]_[A-Za-z0-9]{36,}|github_pat_[A-Za-z0-9_]{40,})\b")),
    ("GitLab token", re.compile(r"\bglpat-[A-Za-z0-9_-]{20,}\b")),
    ("API key (sk-)", re.compile(r"\bsk-(?:ant-|proj-|live_|test_)?[A-Za-z0-9_-]{24,}\b")),
    ("Slack token", re.compile(r"\bxox[abprs]-[A-Za-z0-9-]{10,}\b")),
    ("Google API key", re.compile(r"\bAIza[0-9A-Za-z_-]{35}\b")),
    ("Vercel/Cloudflare-style token assignment",
     re.compile(r"(?i)\b(?:api[_-]?key|secret|token|passwd|password)\s*[:=]\s*['\"][A-Za-z0-9_\-+/=]{24,}['\"]")),
]

FORCE_PUSH = re.compile(r"\bgit\b[^;&|\n]*\bpush\b[^;&|\n]*(?:\s--force(?:-with-lease)?\b|\s-[a-zA-Z]*f[a-zA-Z]*\b|\s\+\S)")
RECURSIVE_RM = re.compile(r"\brm\b[^;&|\n]*\s(?:-[a-zA-Z]*[rR][a-zA-Z]*|--recursive)\b")
GIT_COMMIT = re.compile(r"\bgit\b[^;&|\n]*\bcommit\b")


def strings_in(value):
    if isinstance(value, str):
        yield value
    elif isinstance(value, dict):
        for v in value.values():
            yield from strings_in(v)
    elif isinstance(value, list):
        for v in value:
            yield from strings_in(v)


def find_secret(text):
    for label, pattern in SECRET_PATTERNS:
        if pattern.search(text):
            return label
    return None


def block(reason):
    print(f"Blocked by .claude/hooks/guard.py: {reason}", file=sys.stderr)
    sys.exit(2)


def main():
    try:
        data = json.load(sys.stdin)
    except (json.JSONDecodeError, ValueError):
        return 0  # not a hook payload we understand; let the normal permission flow decide
    tool = data.get("tool_name", "")
    tool_input = data.get("tool_input", {}) or {}

    if tool in ("Write", "Edit", "MultiEdit", "NotebookEdit"):
        path = str(tool_input.get("file_path") or tool_input.get("notebook_path") or "")
        if re.search(r"(^|/)\.env(\.|$)", path):
            block(f"writing to an env file is not allowed ({path}); secrets arrive as runtime values")
        for s in strings_in(tool_input):
            label = find_secret(s)
            if label:
                block(f"content contains a key-shaped string ({label}); never put secrets in files (rule 8)")

    elif tool == "Bash":
        cmd = str(tool_input.get("command") or "")
        label = find_secret(cmd)
        if label:
            block(f"command contains a key-shaped string ({label}) (rule 8)")
        if FORCE_PUSH.search(cmd):
            block("force-push is not allowed")
        if RECURSIVE_RM.search(cmd):
            block("recursive rm is not allowed; delete specific files instead")
        if GIT_COMMIT.search(cmd):
            cwd = data.get("cwd") or os.environ.get("CLAUDE_PROJECT_DIR") or "."
            try:
                diff = subprocess.run(
                    ["git", "diff", "--cached", "--no-color", "-U0"],
                    cwd=cwd, capture_output=True, text=True, timeout=20,
                ).stdout
            except (OSError, subprocess.SubprocessError):
                diff = ""
            added = "\n".join(l[1:] for l in diff.splitlines() if l.startswith("+") and not l.startswith("+++"))
            label = find_secret(added)
            if label:
                block(f"staged changes contain a key-shaped string ({label}); unstage it before committing")
    return 0


if __name__ == "__main__":
    sys.exit(main())
