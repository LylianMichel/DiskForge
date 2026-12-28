#!/usr/bin/env python3
"""P07-042: parser-visible NSIS payload bytes only; never execute or install."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import queue
import re
import stat
import struct
import subprocess
import sys
import threading
import time

MAX_APP = 256 * 1024 * 1024
MAX_LIST = 128 * 1024
MAX_ERR = 16 * 1024
BRANCH = "test/p07-042-nsis-extract-arm64-qa"
TOOL = Path(r"C:\Program Files\7-Zip\7z.exe")
ALLOWED_ENTRY = {"diskforge.exe", r"$INSTDIR\diskforge.exe"}


class Refused(ValueError):
    pass


def check(ok, reason):
    if not ok:
        raise Refused(reason)


def bounded_command(argv, out_limit, timeout=60, cwd=None):
    """Bound both pipes concurrently. Never use shell or an output path."""
    check(0 <= out_limit <= MAX_APP and timeout > 0, "invalid subprocess limits")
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
        check(0 < info.st_size <= MAX_APP and info.st_nlink == 1,
              "file outside size/link bounds")
    return path


def digest(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest().upper()


def parse_fields(lines, allowed, required):
    fields = {}
    for line in lines:
        match = re.fullmatch(r"([A-Za-z][A-Za-z0-9 ]*) = (.*)", line)
        check(match is not None, "malformed technical record")
        key, value = match.groups()
        check(key in allowed and key not in fields, "unknown or duplicate technical field")
        check(not any(ord(ch) < 32 or ord(ch) > 126 for ch in value),
              "unexpected technical field characters")
        fields[key] = value
    check(required.issubset(fields), "technical record missing required field")
    return fields


def normalized_entry(value):
    check(1 <= len(value) <= 256, "archive entry length")
    parts = value.split("\\")
    check(all(parts), "absolute or empty path component")
    check(all(part not in {".", ".."} and not part.endswith((".", " "))
              for part in parts), "unsafe archive path component")
    for pos, part in enumerate(parts):
        if pos == 0 and part in {"$INSTDIR", "$PLUGINSDIR"}:
            continue
        check(re.fullmatch(r"[A-Za-z0-9_. -]+", part) is not None,
              "unsafe archive name")
        check(part.split(".")[0].upper() not in
              {"CON", "PRN", "AUX", "NUL", *(f"COM{i}" for i in range(1, 10)),
               *(f"LPT{i}" for i in range(1, 10))}, "reserved archive name")
    return "\\".join(parts).casefold()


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


def parse_listing(data, expected_archive, expected_size):
    """Only the tool-visible record view, not the underlying NSIS script."""
    text = bytes(data).decode("utf-8", errors="strict").replace("\r\n", "\n")
    check("\r" not in text and "\0" not in text, "bad technical output encoding")
    check(not re.search(r"(?im)^\s*(warning|error|headers? error|data error)\b", text),
          "archive warning or error")
    lines = text.splitlines()
    markers = [i for i, line in enumerate(lines) if line == "--"]
    dividers = [i for i, line in enumerate(lines) if line == "----------"]
    check(len(markers) == len(dividers) == 1 and markers[0] < dividers[0],
          "missing/ambiguous technical archive boundary")
    preamble = [line for line in lines[:markers[0]] if line]
    check(len(preamble) == 4 and reviewed_banner(preamble[0]) and
          preamble[1] == "Scanning the drive for archives:" and
          re.fullmatch(r"1 file, [0-9]+ bytes(?: \([0-9.]+ [KMGT]?i?B\))?", preamble[2]) and
          preamble[3] == f"Listing archive: {expected_archive}",
          "unexpected or ambiguous technical preamble")
    # Standard header fields emitted by 7-Zip for the NSIS handler.
    header_lines = [line for line in lines[markers[0]+1:dividers[0]] if line]
    header = parse_fields(header_lines, {
        "Path", "Type", "Physical Size", "Headers Size", "Offset", "Method",
        "Solid", "SubType", "Comment", "Tail Size", "Embedded Stub Size",
        "Characteristics",
    }, {"Path", "Type", "Physical Size"})
    check(header["Type"] == "Nsis" and
          Path(header["Path"]) == expected_archive, "archive type or path mismatch")
    check(header["Physical Size"].isdigit() and
          0 < int(header["Physical Size"]) <= MAX_APP, "NSIS size outside bounds")
    blocks = [block.splitlines() for block in
              "\n".join(lines[dividers[0]+1:]).strip("\n").split("\n\n") if block]
    check(1 <= len(blocks) <= 128, "archive record count outside bounds")
    seen = set()
    candidates = []
    total = 0
    for block in blocks:
        fields = parse_fields(block, {
            "Path", "Size", "Packed Size", "Modified", "Created", "Accessed",
            "Attributes", "Method", "Solid", "Offset", "ID", "CRC", "Block",
            "Folder", "Encrypted",
        }, {"Path", "Size"})
        name = fields["Path"]
        normalized = normalized_entry(name)
        check(normalized not in seen, "duplicate normalized archive entry")
        seen.add(normalized)
        check(fields["Size"].isdigit(), "missing or unknown archive size")
        size = int(fields["Size"])
        total += size
        check(0 <= size <= MAX_APP and total <= MAX_APP, "archive size exceeds bounds")
        if "Packed Size" in fields and fields["Packed Size"]:
            check(fields["Packed Size"].isdigit() and
                  int(fields["Packed Size"]) <= MAX_APP, "invalid packed size")
        check(fields.get("Folder", "-") == "-" and fields.get("Encrypted", "-") == "-",
              "unexpected directory or encrypted entry")
        # No explicit link/reparse fields accepted; reject any nonstandard attributes.
        check(re.fullmatch(r"[AHRS_ .-]*", fields.get("Attributes", "")) is not None,
              "unexpected archive attributes")
        if normalized.split("\\")[-1] == "diskforge.exe":
            check(name in ALLOWED_ENTRY and size == expected_size,
                  "ambiguous or wrong-size application payload")
            candidates.append(name)
    check(len(candidates) == 1, "unique literal application payload not established")
    return candidates[0]


def validate_pe(data, expected_size, expected_hash):
    check(len(data) == expected_size and len(data) >= 70 and data[:2] == b"MZ",
          "wrong payload length or MZ")
    offset, = struct.unpack_from("<I", data, 0x3c)
    check(64 <= offset <= len(data) - 6 and data[offset:offset+4] == b"PE\0\0",
          "invalid PE offset/signature")
    check(struct.unpack_from("<H", data, offset+4)[0] == 0xaa64, "wrong PE machine")
    actual_hash = hashlib.sha256(data).hexdigest().upper()
    check(actual_hash == expected_hash, "payload hash mismatch")
    return actual_hash


def verify():
    expected_env = {
        "GITHUB_ACTIONS": "true", "RUNNER_ENVIRONMENT": "github-hosted",
        "RUNNER_OS": "Windows", "RUNNER_ARCH": "ARM64",
        "GITHUB_REPOSITORY": "LylianMichel/DiskForge",
        "GITHUB_EVENT_NAME": "pull_request", "GITHUB_HEAD_REF": BRANCH,
        "GITHUB_BASE_REF": "dev", "DISKFORGE_TARGET": "aarch64-pc-windows-msvc",
        "DISKFORGE_PE": "0xAA64",
    }
    check(os.name == "nt" and all(os.environ.get(k) == v for k, v in expected_env.items()),
          "hosted QA-only scope not established")
    check(re.fullmatch(r"refs/pull/[0-9]+/merge", os.environ.get("GITHUB_REF", "")),
          "PR merge reference absent")
    event = json.loads(Path(os.environ["GITHUB_EVENT_PATH"]).read_text(encoding="utf-8"))
    pr = event["pull_request"]
    check(pr["head"]["ref"] == BRANCH and pr["base"]["ref"] == "dev" and
          pr["head"]["repo"]["full_name"] == pr["base"]["repo"]["full_name"]
          == expected_env["GITHUB_REPOSITORY"], "unexpected PR repositories")
    # Existing workflow independently verifies raw commit parents and computes transformed hash.
    manifest_path = ordinary(Path("package-candidate/build-info.json"))
    check(manifest_path.stat().st_size <= 8192, "manifest too large")
    manifest = json.loads(manifest_path.read_text(encoding="utf-8-sig"))
    check(manifest["commit"] == os.environ["GITHUB_SHA"] and
          manifest["target"] == expected_env["DISKFORGE_TARGET"] and
          manifest["status"] == "candidate-unsigned" and
          manifest["app_certificate_table_absent"] is True, "manifest provenance mismatch")
    check(re.fullmatch(r"[A-Za-z0-9._-]+-setup\.exe", manifest["installer"]),
          "unexpected installer basename")
    size = manifest["app_size"]
    check(type(size) is int and 70 <= size <= MAX_APP, "invalid manifest app size")
    for key in ("installer_sha256", "app_sha256", "nsis_app_sha256"):
        check(re.fullmatch(r"[0-9A-F]{64}", manifest[key]), "invalid manifest hash")
    check(manifest["nsis_app_sha256"] != manifest["app_sha256"], "raw and payload hash equal")
    setup = ordinary(Path("package-candidate") / manifest["installer"])
    raw = ordinary(Path("portable-candidate/diskforge.exe"))
    tool = ordinary(TOOL)
    dll = ordinary(TOOL.with_name("7z.dll"))
    paths = (setup, raw, tool, dll, manifest_path)
    before = [digest(path) for path in paths]
    check(before[:2] == [manifest["installer_sha256"], manifest["app_sha256"]] and
          raw.stat().st_size == size, "candidate hash or size mismatch")
    try:
        info = bytes(bounded_command([str(tool), "i", "-sccUTF-8"], MAX_LIST, cwd=tool.parent))
        try:
            verify_tool_info(info)
        except (Refused, UnicodeDecodeError):
            # Diagnostic metadata only. The original refusal is always re-raised.
            print("P07_042_NSIS_TOOL_INFO_DIAGNOSTIC " +
                  json.dumps(tool_info_diagnostic(info), sort_keys=True), file=sys.stderr)
            raise
        listing = bounded_command(
            [str(tool), "l", "-tNSIS", "-slt", "-sccUTF-8", "-bd", "-r-", "--", str(setup)],
            MAX_LIST, cwd=tool.parent,
        )
        entry = parse_listing(listing, setup, size)
        payload = bounded_command(
            [str(tool), "e", "-tNSIS", "-so", "-spd", "-ssc", "-r-", "-bd",
             "-bso0", "-bsp0", "-bse2", "--", str(setup), entry],
            size, cwd=tool.parent,
        )
        actual = validate_pe(payload, size, manifest["nsis_app_sha256"])
    finally:
        check([digest(path) for path in paths] == before, "candidate or tool changed")
    return {
        "scope": "parser-visible-single-payload-bytes-only",
        "entry": entry, "actual_sha256": actual, "actual_size": len(payload),
        "machine": "0xAA64", "tool_version": "26.06",
        "tool_exe_sha256": before[2], "tool_dll_sha256": before[3],
        "installer_sha256": before[0], "raw_app_sha256": before[1],
        "archive_listing_sha256": hashlib.sha256(listing).hexdigest().upper(),
        "signature_validation": "NOT_RUN", "clean_vm_standard_user": "NOT_RUN",
        "install": "NOT_RUN", "launch": "NOT_RUN", "uninstall": "NOT_RUN",
        "restore": "NOT_RUN",
    }


def self_test():
    sample = Path("test-setup.exe").absolute()
    prefix = (f"7-Zip 26.06 (arm64)\n\nScanning the drive for archives:\n"
              f"1 file, 34 bytes\n\nListing archive: {sample}\n\n--\n"
              f"Path = {sample}\nType = Nsis\nPhysical Size = 34\n\n----------\n")
    body = "Path = diskforge.exe\nSize = 74\nPacked Size = 20\n"
    check(parse_listing((prefix+body).encode(), sample, 74) == "diskforge.exe", "listing control")
    check(parse_listing((prefix+body.replace("diskforge.exe", r"$INSTDIR\diskforge.exe")).encode(),
                        sample, 74) == r"$INSTDIR\diskforge.exe", "symbolic root control")

    def rejects(fn):
        try:
            fn()
        except (Refused, UnicodeDecodeError):
            return
        raise AssertionError("negative case accepted")

    tool_info = b"7-Zip 26.06 (arm64)\n\nFormats:\n  0  ..... Nsis nsis\nCodecs:\n"
    verify_tool_info(tool_info)
    verify_tool_info(tool_info.replace(b"\n", b"\r\n"))
    rejects(lambda: verify_tool_info(tool_info.replace(b"\n", b"\r")))
    for separator in ("\u0085", "\u2028", "\u2029", "\x0b", "\x0c", "\x1c", "\x1d", "\x1e", "\0", "\t"):
        rejects(lambda: verify_tool_info(tool_info.replace(b"\n", separator.encode("utf-8"), 1)))
    rejects(lambda: verify_tool_info(tool_info.replace(b"  0  ..... Nsis nsis", b"Nsis")))
    rejects(lambda: verify_tool_info(tool_info.replace(b"Codecs:", b"  0  ..... Nsis nsis\nCodecs:")))
    rejects(lambda: verify_tool_info(tool_info.replace(b"Codecs:", b"Formats:\nCodecs:")))
    rejects(lambda: verify_tool_info(tool_info.replace(b"Codecs:", b"Other:")))
    rejects(lambda: verify_tool_info(tool_info.replace(b"Formats:", b"Not a table:")))
    rejects(lambda: verify_tool_info(tool_info.replace(b"Codecs:", b" 7-Zip 26.06\nCodecs:")))
    rejects(lambda: verify_tool_info(tool_info.replace(b"26.06", b"26.06.1")))
    rejects(lambda: verify_tool_info(tool_info.replace(b"26.06", b"26.06-beta")))
    rejects(lambda: verify_tool_info(tool_info+b"x" * MAX_LIST))
    for wrong in ("26.06.1", "26.06-beta", "26.07"):
        rejects(lambda: verify_tool_info(f"7-Zip {wrong} (arm64)\nNsis\n".encode()))
    rejects(lambda: verify_tool_info(b"7-Zip 26.06\n7-Zip 26.06\nNsis\n"))
    rejects(lambda: verify_tool_info(b"7-Zip 26.06\nZip\n"))
    leading = b"\n 7-Zip 26.06 (arm64)\n\nFormats:\n  0  ..... Nsis nsis\nCodecs:\n"
    summary = tool_info_diagnostic(leading)
    check(summary == {
        "info_sha256": hashlib.sha256(leading).hexdigest().upper(), "utf8": True,
        "banner_count_col0": 0, "banner_count_single_space": 1,
        "reviewed_version_col0": False, "reviewed_version_single_space": True,
        "nsis_format_row_observed": True,
    }, "leading-space diagnostic")
    rejects(lambda: verify_tool_info(leading))  # Existing refusal unchanged.
    shifted = tool_info_diagnostic(leading.replace(b" 7-Zip", b"7-Zip"))
    check(shifted["banner_count_col0"] == 1 and shifted["reviewed_version_col0"] and
          shifted["banner_count_single_space"] == 0, "column-zero diagnostic")
    for wrong in (b"26.06.1", b"26.06-beta"):
        check(not tool_info_diagnostic(leading.replace(b"26.06", wrong))[
            "reviewed_version_single_space"], "version suffix diagnostic")
    check(not tool_info_diagnostic(leading.replace(b" Nsis nsis", b" Other nsis"))[
        "nsis_format_row_observed"], "non-format NSIS diagnostic")
    check(not tool_info_diagnostic(leading.replace(b"  0  ..... Nsis nsis", b"arbitrary Nsis nsis"))[
        "nsis_format_row_observed"], "non-row NSIS diagnostic")
    check(not tool_info_diagnostic(leading.replace(b"Codecs:", b"Formats:\nCodecs:"))[
        "nsis_format_row_observed"], "ambiguous Formats diagnostic")
    doubled = tool_info_diagnostic(leading + b"\n 7-Zip 26.06\n")
    check(doubled["banner_count_single_space"] == 2 and
          not doubled["reviewed_version_single_space"], "duplicate banner diagnostic")
    check(not tool_info_diagnostic(b"\xff")["utf8"], "invalid UTF-8 diagnostic")
    # Only numbers, booleans and hash may leave this diagnostic, never tool text.
    secret = tool_info_diagnostic(leading + b"secret-path-marker\n")
    check("secret-path-marker" not in json.dumps(secret), "diagnostic redaction")
    rejects(lambda: tool_info_diagnostic(b"x" * (MAX_LIST + 1)))
    cases = [
        prefix.replace("26.06", "26.06.1")+body,
        prefix.replace("26.06", "26.06-beta")+body,
        prefix.replace("26.06", "26.07")+body,
        prefix.replace("Scanning the drive for archives:", "7-Zip 26.06")+body,
        prefix.replace("Scanning the drive for archives:", "unrecognized preamble")+body,
        prefix.replace("Scanning the drive for archives:", "Scanning the drive for archives:\nWarning-ish unknown line")+body,
        prefix+body+"\n"+body.replace("diskforge.exe", "DISKFORGE.EXE"),
        prefix+body+"\n"+body.replace("diskforge.exe", r"$INSTDIR\diskforge.exe"),
        prefix+body.replace("diskforge.exe", r"..\diskforge.exe"),
        prefix+body.replace("diskforge.exe", r"C:\diskforge.exe"),
        prefix+body.replace("diskforge.exe", "diskforge.exe:stream"),
        prefix+body.replace("diskforge.exe", r"other\diskforge.exe"),
        prefix+body.replace("Size = 74", "Size = "),
        prefix+body.replace("Size = 74", "Size = 75"),
        prefix+body+"Link = evil\n",
        prefix+body.replace("Size = 74", "Size = 74\nSize = 74"),
        prefix.replace("Type = Nsis", "Type = PE")+body,
        prefix+body+"Warning: bad\n",
        prefix+body.replace("diskforge.exe", "@diskforge.exe"),
    ]
    for case in cases:
        rejects(lambda: parse_listing(case.encode(), sample, 74))
    data = bytearray(74)
    data[:2] = b"MZ"
    struct.pack_into("<I", data, 0x3c, 64)
    data[64:68] = b"PE\0\0"
    struct.pack_into("<H", data, 68, 0xaa64)
    sha = hashlib.sha256(data).hexdigest().upper()
    check(validate_pe(data, 74, sha) == sha, "PE control")
    rejects(lambda: validate_pe(data+b"X", 74, sha))
    rejects(lambda: validate_pe(data, 74, "0"*64))
    data[69] = 0x86
    rejects(lambda: validate_pe(data, 74, sha))
    py = sys.executable
    check(bounded_command([py, "-c", "import sys; sys.stdout.buffer.write(b'abc')"], 3)
          == b"abc", "bounded stdout control")
    rejects(lambda: bounded_command([py, "-c", "print('x'*100000)"], 3))
    rejects(lambda: bounded_command([py, "-c", "import sys;sys.stderr.write('error')"], 3))
    rejects(lambda: bounded_command([py, "-c", "import sys;sys.stderr.write('x'*100000)"], 3))
    rejects(lambda: bounded_command([py, "-c", "import sys;sys.exit(1)"], 3))
    rejects(lambda: bounded_command([py, "-c", "import time;time.sleep(10)"], 3, 0.2))
    print("P07_042_NSIS_EXTRACT_SELF_TEST_PASS")


if __name__ == "__main__":
    opts = argparse.ArgumentParser(description=__doc__)
    mode = opts.add_mutually_exclusive_group(required=True)
    mode.add_argument("--self-test", action="store_true")
    mode.add_argument("--verify", action="store_true")
    args = opts.parse_args()
    try:
        if args.self_test:
            self_test()
        else:
            print(json.dumps(verify(), sort_keys=True))
    except (Refused, OSError, UnicodeError, ValueError, KeyError, TypeError,
            subprocess.SubprocessError) as exc:
        # Never emit raw tool output, absolute paths or exception data from filesystem.
        print("P07_042_NSIS_VISIBLE_PAYLOAD_NOT_RUN_OR_REFUSED", file=sys.stderr)
        if isinstance(exc, Refused):
            print(str(exc), file=sys.stderr)
        sys.exit(1)
