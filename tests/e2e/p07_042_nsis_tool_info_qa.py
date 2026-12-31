#!/usr/bin/env python3
"""Independent hosted ARM64 7-Zip info diagnostic; never opens an archive."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import queue
import re
import stat
import subprocess
import sys
import threading
import time
import unicodedata

MAX_TOOL = 64 * 1024 * 1024
MAX_LIST = 128 * 1024
MAX_ERR = 16 * 1024
BRANCH = "test/p07-042-nsis-tool-info-qa"
BASE = "c88056dacc00b27f3a66b42a4eecf6dbdd560598"
TOOL = Path(r"C:\Program Files\7-Zip\7z.exe")


class Refused(ValueError):
    pass


def check(ok, reason):
    if not ok:
        raise Refused(reason)


def bounded_command(argv, out_limit, timeout=60, cwd=None):
    """Bound both pipes concurrently. Never use shell or an output path."""
    check(0 <= out_limit <= MAX_LIST and timeout > 0, "invalid subprocess limits")
    proc = subprocess.Popen(
        argv, shell=False, stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, cwd=cwd,
        creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0),
    )
    stop = threading.Event()
    messages = queue.Queue(maxsize=8)
    buffers = [bytearray(), bytearray()]
    limits = [out_limit, MAX_ERR]
    done = set()
    deadline = time.monotonic() + timeout

    def send(item):
        while not stop.is_set():
            try:
                messages.put(item, timeout=0.05)
                return
            except queue.Full:
                pass

    def reader(index, pipe):
        try:
            while not stop.is_set():
                data = pipe.read1(65536)
                if not data:
                    break
                send((index, data))
        except OSError:
            send((index, False))
        finally:
            send((index, None))

    workers = [threading.Thread(target=reader, args=(i, pipe), daemon=True)
               for i, pipe in enumerate((proc.stdout, proc.stderr))]
    try:
        for thread in workers:
            thread.start()
        while len(done) != 2:
            remaining = deadline - time.monotonic()
            check(remaining > 0, "subprocess timeout")
            try:
                index, data = messages.get(timeout=min(remaining, 0.1))
            except queue.Empty:
                continue
            check(data is not False, "pipe read failure")
            if data is None:
                done.add(index)
            else:
                check(len(buffers[index]) + len(data) <= limits[index],
                      "subprocess output exceeds bound")
                buffers[index].extend(data)
        remaining = deadline - time.monotonic()
        check(remaining > 0, "subprocess timeout")
        try:
            status = proc.wait(timeout=remaining)
        except subprocess.TimeoutExpired as exc:
            raise Refused("subprocess timeout") from exc
        check(status == 0 and not buffers[1], "subprocess nonzero exit or stderr")
        return buffers[0]
    finally:
        stop.set()
        if proc.poll() is None:
            proc.kill()
        proc.wait(timeout=5)
        for thread in workers:
            if thread.ident is not None:
                thread.join(timeout=2)
        check(all(not thread.is_alive() for thread in workers), "pipe thread did not exit")
        proc.stdout.close()
        proc.stderr.close()


def ordinary(path, directory=False):
    """Ensure every existing component is ordinary, not reparse or symlink."""
    path = path.absolute()
    for part in reversed((path, *path.parents)):
        info = part.lstat()
        check(not stat.S_ISLNK(info.st_mode) and not
              (getattr(info, "st_file_attributes", 0)
               & getattr(stat, "FILE_ATTRIBUTE_REPARSE_POINT", 0x400)),
              "non-ordinary path")
    info = path.lstat()
    check(stat.S_ISDIR(info.st_mode) if directory else stat.S_ISREG(info.st_mode),
          "unexpected path type")
    if not directory:
        check(0 < info.st_size <= MAX_TOOL and info.st_nlink == 1,
              "file outside size/link bounds")
    return path


def digest(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest().upper()


def reviewed_banner(line):
    return re.fullmatch(r"7-Zip(?: \([A-Za-z0-9._ -]+\))? 26\.06(?=\s|$)(?: [\x20-\x7e]*)?", line) is not None


def strict_nsis_format_row(lines):
    """Observe exactly one numbered NSIS format record in the advertised table."""
    format_headers = [i for i, line in enumerate(lines) if line.strip() == "Formats:"]
    other_headers = [i for i, line in enumerate(lines)
                     if line.strip() in {"Codecs:", "Hashers:"}]
    if len(format_headers) != 1:
        return False
    start = format_headers[0]
    ends = [i for i in other_headers if i > start]
    if not ends:
        return False
    rows = [line for line in lines[start+1:min(ends)] if 0 < len(line) <= 1024]
    return sum(
        re.fullmatch(r" *[0-9]{1,3} +[A-Za-z0-9.*-]{3,48} +Nsis +nsis(?: +[ -~]*)?", line)
        is not None for line in rows
    ) == 1


def verify_tool_info(data):
    check(len(data) <= MAX_LIST, "tool info exceeds bound")
    info_text = bytes(data).decode("utf-8", errors="strict").replace("\r\n", "\n")
    # Windows text-mode output may use CRLF. Only that sequence is normalized.
    # No bare CR, control chars, Unicode separators or whitespace normalization.
    check(all(ch == "\n" or 32 <= ord(ch) <= 126 for ch in info_text),
          "unexpected tool info character or line ending")
    lines = info_text.split("\n")
    banners = [line for line in lines if line.lstrip(" ").startswith("7-Zip")]
    check(len(banners) == 1 and reviewed_banner(banners[0]) and
          strict_nsis_format_row(lines),
          "reviewed 7-Zip version or NSIS support absent")


def tool_info_diagnostic(data):
    """Bounded, non-authoritative metadata; never changes the acceptance predicate."""
    check(len(data) <= MAX_LIST, "diagnostic info exceeds bound")
    summary = {
        "info_sha256": hashlib.sha256(data).hexdigest().upper(),
        "utf8": False,
        "banner_count_col0": 0,
        "banner_count_single_space": 0,
        "reviewed_version_col0": False,
        "reviewed_version_single_space": False,
        "nsis_format_row_observed": False,
    }
    try:
        lines = bytes(data).decode("utf-8", errors="strict").splitlines()
    except UnicodeDecodeError:
        return summary
    summary["utf8"] = True
    column_zero = [line for line in lines if line.startswith("7-Zip")]
    one_space = [line[1:] for line in lines if line.startswith(" 7-Zip")]
    summary["banner_count_col0"] = len(column_zero)
    summary["banner_count_single_space"] = len(one_space)
    summary["reviewed_version_col0"] = len(column_zero) == 1 and reviewed_banner(column_zero[0])
    summary["reviewed_version_single_space"] = len(one_space) == 1 and reviewed_banner(one_space[0])
    # Same row schema as the gate, but this summary is diagnostic only.
    summary["nsis_format_row_observed"] = strict_nsis_format_row(lines)
    return summary


def tool_info_character_counts(data):
    """Bounded counts only; no text, codepoints, offsets or paths are returned."""
    check(len(data) <= MAX_LIST, "diagnostic info exceeds bound")
    summary = {"byte_count": len(data), "utf8": False}
    try:
        text = bytes(data).decode("utf-8", errors="strict")
    except UnicodeDecodeError:
        return summary
    summary["utf8"] = True
    pairs = text.count("\r\n")
    rest = text.replace("\r\n", "")
    counts = {
        "crlf_pairs": pairs, "bare_cr": 0, "bare_lf": 0, "ht": 0, "nul": 0,
        "other_c0": 0, "del": 0, "c1": 0, "unicode_line_paragraph_separator": 0,
        "unicode_space_separator": 0, "unicode_other_control": 0,
        "ascii_printable": 0, "non_ascii_other": 0,
    }
    for ch in rest:
        n = ord(ch)
        if ch == "\r":
            key = "bare_cr"
        elif ch == "\n":
            key = "bare_lf"
        elif ch == "\t":
            key = "ht"
        elif n == 0:
            key = "nul"
        elif n < 32:
            key = "other_c0"
        elif n == 127:
            key = "del"
        elif 128 <= n <= 159:
            key = "c1"
        elif 32 <= n <= 126:
            key = "ascii_printable"
        else:
            category = unicodedata.category(ch)
            if category in {"Zl", "Zp"}:
                key = "unicode_line_paragraph_separator"
            elif category == "Zs":
                key = "unicode_space_separator"
            elif category.startswith("C"):
                key = "unicode_other_control"
            else:
                key = "non_ascii_other"
        counts[key] += 1
    summary.update(counts)
    return summary


def probe():
    expected_env = {
        "GITHUB_ACTIONS": "true", "RUNNER_ENVIRONMENT": "github-hosted",
        "RUNNER_OS": "Windows", "RUNNER_ARCH": "ARM64",
        "GITHUB_REPOSITORY": "LylianMichel/DiskForge",
        "GITHUB_EVENT_NAME": "pull_request", "GITHUB_HEAD_REF": BRANCH,
        "GITHUB_BASE_REF": "dev", "DF_QA_TOOL_INFO": "REVIEWED_INFO_ONLY",
    }
    check(os.name == "nt" and all(os.environ.get(k) == v for k, v in expected_env.items()),
          "hosted QA-only scope not established")
    check(re.fullmatch(r"refs/pull/[0-9]+/merge", os.environ.get("GITHUB_REF", "")),
          "PR merge reference absent")
    event = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text(encoding="utf-8"))
    pr = event["pull_request"]
    check(event["action"] == "opened" and pr["draft"] is True and
          pr["head"]["ref"] == BRANCH and pr["base"]["ref"] == "dev" and
          pr["base"]["sha"] == BASE and
          pr["head"]["repo"]["full_name"] == pr["base"]["repo"]["full_name"]
          == expected_env["GITHUB_REPOSITORY"], "unexpected PR provenance")
    tool = ordinary(TOOL)
    dll = ordinary(TOOL.with_name("7z.dll"))
    paths = (tool, dll)
    before = [digest(path) for path in paths]
    try:
        # Fixed preinstalled tool, one info command; no archive input or output.
        info = bytes(bounded_command([str(tool), "i", "-sccUTF-8"], MAX_LIST, cwd=tool.parent))
    finally:
        check([digest(path) for path in paths] == before, "tool changed during info diagnostic")
    summary = tool_info_diagnostic(info)
    summary.update({
        "characters": tool_info_character_counts(info),
        "tool_exe_sha256": before[0], "tool_dll_sha256": before[1],
        "scope": "tool-info-only", "archive_opened": False, "extraction_run": False,
        "install_run": False,
    })
    # Emit only controlled scalar/aggregate fields, even if the predicate will refuse.
    print("P07_042_NSIS_TOOL_INFO_INDEPENDENT " + json.dumps(summary, sort_keys=True))
    verify_tool_info(info)
    print("P07_042_NSIS_TOOL_INFO_PREDICATE_PASS_ONLY")


def self_test():
    sample = b"7-Zip 26.06 (arm64)\n\nFormats:\n  0  ..... Nsis nsis\nCodecs:\n"
    verify_tool_info(sample)
    verify_tool_info(sample.replace(b"\n", b"\r\n"))

    def rejects(fn):
        try:
            fn()
        except (Refused, UnicodeDecodeError):
            return
        raise AssertionError("negative case accepted")

    leading = sample.replace(b"7-Zip", b" 7-Zip", 1)
    diag = tool_info_diagnostic(leading)
    check(diag["banner_count_single_space"] == 1 and diag["reviewed_version_single_space"] and
          diag["nsis_format_row_observed"], "diagnostic leading-space observation")
    rejects(lambda: verify_tool_info(leading))
    for wrong in (b"26.06.1", b"26.06-beta", b"26.07"):
        rejects(lambda: verify_tool_info(sample.replace(b"26.06", wrong)))
    rejects(lambda: verify_tool_info(sample.replace(b"Codecs:", b"Formats:\nCodecs:")))
    rejects(lambda: verify_tool_info(sample.replace(b"Codecs:", b"  0  ..... Nsis nsis\nCodecs:")))
    rejects(lambda: verify_tool_info(sample.replace(b"  0  ..... Nsis nsis", b"arbitrary Nsis nsis")))
    rejects(lambda: verify_tool_info(sample.replace(b"Codecs:", b"7-Zip 26.06\nCodecs:")))
    rejects(lambda: verify_tool_info(sample.replace(b"\n", b"\r")))
    for separator in ("\u0085", "\u2028", "\u2029", "\x0b", "\x0c", "\x1c", "\x1d", "\x1e", "\0", "\t"):
        rejects(lambda: verify_tool_info(sample.replace(b"\n", separator.encode("utf-8"), 1)))
    rejects(lambda: verify_tool_info(sample+b"x" * MAX_LIST))
    category_sample = "A\r\nB\nC\r\t\0\x01\x7f\u0085\u2028\u2029\u00a0\u200b\u00e9".encode("utf-8")
    check(tool_info_character_counts(category_sample) == {
        "byte_count": len(category_sample), "utf8": True, "crlf_pairs": 1,
        "bare_cr": 1, "bare_lf": 1, "ht": 1, "nul": 1, "other_c0": 1,
        "del": 1, "c1": 1, "unicode_line_paragraph_separator": 2,
        "unicode_space_separator": 1, "unicode_other_control": 1,
        "ascii_printable": 3, "non_ascii_other": 1,
    }, "aggregate character count partition")
    check(tool_info_character_counts(b"\xff") == {"byte_count": 1, "utf8": False},
          "invalid UTF-8 count")
    rejects(lambda: tool_info_character_counts(b"x" * (MAX_LIST + 1)))
    rejects(lambda: verify_tool_info(sample+category_sample))
    check("secret-marker" not in json.dumps(tool_info_character_counts(b"secret-marker")),
          "diagnostic redaction")
    # Local synthetic pipe tests only. Not invoked by hosted workflow.
    py = sys.executable
    check(bounded_command([py, "-c", "import sys; sys.stdout.buffer.write(b'abc')"], 3)
          == b"abc", "bounded stdout control")
    rejects(lambda: bounded_command([py, "-c", "print('x'*100000)"], 3))
    rejects(lambda: bounded_command([py, "-c", "import sys;sys.stderr.write('error')"], 3))
    rejects(lambda: bounded_command([py, "-c", "import sys;sys.stderr.write('x'*100000)"], 3))
    rejects(lambda: bounded_command([py, "-c", "import sys;sys.exit(1)"], 3))
    rejects(lambda: bounded_command([py, "-c", "import time;time.sleep(10)"], 3, 0.2))
    print("P07_042_NSIS_TOOL_INFO_SELF_TEST_PASS")


if __name__ == "__main__":
    opts = argparse.ArgumentParser(description=__doc__)
    mode = opts.add_mutually_exclusive_group(required=True)
    mode.add_argument("--self-test", action="store_true")
    mode.add_argument("--probe", action="store_true")
    args = opts.parse_args()
    try:
        if args.self_test:
            self_test()
        else:
            probe()
    except (Refused, OSError, UnicodeError, ValueError, KeyError, TypeError,
            subprocess.SubprocessError) as exc:
        # No raw exceptions, tool output, filesystem paths or arbitrary text.
        print("P07_042_NSIS_TOOL_INFO_UNKNOWN_OR_REFUSED", file=sys.stderr)
        if isinstance(exc, Refused):
            print(str(exc), file=sys.stderr)
        sys.exit(1)
