#!/usr/bin/env python3
"""Exercise the same explicit Linux installer CLI used by a local operator."""
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import stat
import subprocess
import sys
import tempfile

REPO = Path(__file__).resolve().parents[1]
SCRIPT = REPO / "scripts/homecloud-install-local.py"
BINARY = "homecloud-service"
MANIFEST = "manifest.json"


def require(condition, label):
    if not condition:
        raise RuntimeError(label)


def run(args, ok=True, text=False):
    result = subprocess.run(args, stdin=subprocess.DEVNULL, capture_output=True,
                            timeout=660, check=False)
    require((result.returncode == 0) == ok, "unexpected command exit")
    output = result.stdout + result.stderr
    if text:
        return output.decode("utf-8").strip()
    return output


def private(path, mode=0o700):
    path.mkdir(mode=mode)
    return path


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def cli(action, *args, ok=True, contains=None):
    out = run([sys.executable, "-B", str(SCRIPT), action, *map(str, args)], ok)
    if contains is not None:
        require(contains in out, "expected CLI diagnostic missing")
    if not ok:
        require(b"FAIL:" in out and b"Traceback" not in out, "refusal not explicit")
    return out


def copy_package(source, root, name):
    package = private(root / name)
    for file in (BINARY, MANIFEST):
        shutil.copyfile(source / file, package / file)
        (package / file).chmod(0o700 if file == BINARY else 0o600)
    return package


def main():
    require(platform.system() == "Linux" and os.geteuid() != 0, "Linux non-root only")
    os.umask(0o077)
    commit = run(["git", "-C", str(REPO), "rev-parse", "HEAD"], text=True)
    lock = digest(REPO / "crates/diskforge-homecloud/Cargo.lock")
    rustc, cargo = run(["rustc", "--version"], text=True), run(["cargo", "--version"], text=True)
    with tempfile.TemporaryDirectory(prefix="df-homecloud-explicit-install-") as work:
        root = Path(work)
        output = private(root / "output")
        pins = ["--commit", commit, "--lock-sha256", lock]
        common = ["--source", REPO, "--output", output, "--rustc", rustc, "--cargo", cargo]
        cli("build", *common, "--commit", "0" * 40, "--lock-sha256", lock,
            ok=False, contains=b"source commit mismatch")
        require(not list(output.iterdir()), "failed build wrote output")
        cli("build", *common, *pins, contains=b"PASS: locked offline service package")
        package = output / "homecloud-package"
        binary_sha, manifest_sha = digest(package / BINARY), digest(package / MANIFEST)
        manifest = json.loads((package / MANIFEST).read_bytes())
        require(manifest["commit"] == commit and manifest["lock_sha256"] == lock
                and manifest["features"] == ["loopback-server"]
                and manifest["executable_sha256"] == binary_sha
                and manifest["offline"] is True, "actual package metadata")
        cli("build", *common, *pins, ok=False, contains=b"destination already exists")
        digest_pins = [*pins, "--binary-sha256", binary_sha, "--manifest-sha256", manifest_sha]

        def install(prefix, package_path=package, expected=digest_pins, ok=True):
            return cli("install", "--prefix", prefix, "--package", package_path,
                       "--confirm-private-install", *expected, ok=ok)

        prefix_a, prefix_b = private(root / "prefix-a"), private(root / "prefix-b")
        install(prefix_a)
        install(prefix_b)
        for prefix in (prefix_a, prefix_b):
            cli("verify", "--prefix", prefix, *digest_pins, contains=b"PASS: installed bytes")
            installed = prefix / "homecloud-portable"
            require(set(p.name for p in prefix.iterdir()) == {"homecloud-portable"}
                    and digest(installed / "bin" / BINARY) == binary_sha
                    and digest(installed / "share" / MANIFEST) == manifest_sha,
                    "actual local installation bytes differ")
            require(stat.S_IMODE((installed / "bin" / BINARY).stat().st_mode) == 0o700
                    and stat.S_IMODE((installed / "share" / MANIFEST).stat().st_mode) == 0o600,
                    "unsafe permission")
        installed_binary = prefix_a / "homecloud-portable/bin" / BINARY
        data = private(root / "store")
        require(b"private store initialized." in run([str(installed_binary), "init", str(data)]),
                "installed binary did not initialize")
        require(b"private store reopened and verified." in run([str(installed_binary), "check", str(data)]),
                "installed binary did not reopen")
        run([str(installed_binary), "init", str(data)], ok=False)
        require(not list((data / "blobs").iterdir()), "fixture unexpectedly contains data")

        # Existing destination and unrelated file are preserved on refusal.
        occupied = private(root / "occupied")
        held = private(occupied / "homecloud-portable")
        sentinel = held / "sentinel"
        sentinel.write_bytes(b"untouched")
        install(occupied, ok=False)
        install(prefix_a, ok=False)
        require(sentinel.read_bytes() == b"untouched"
                and set(p.name for p in occupied.iterdir()) == {"homecloud-portable"},
                "existing installation overwritten")
        cli("verify", "--prefix", prefix_a, *digest_pins)

        empty = private(root / "refused")
        install(package, ok=False)
        require(set(p.name for p in package.iterdir()) == {BINARY, MANIFEST}, "package changed")
        wrong = [*pins, "--binary-sha256", "0" * 64, "--manifest-sha256", manifest_sha]
        install(empty, expected=wrong, ok=False)
        bad = copy_package(package, root, "tampered-binary")
        with (bad / BINARY).open("ab") as stream:
            stream.write(b"altered")
        install(empty, bad, ok=False)
        bad_manifest = copy_package(package, root, "tampered-manifest")
        with (bad_manifest / MANIFEST).open("ab") as stream:
            stream.write(b" ")
        install(empty, bad_manifest, ok=False)
        linked = copy_package(package, root, "linked")
        (linked / BINARY).unlink()
        (linked / BINARY).symlink_to(package / BINARY)
        install(empty, linked, ok=False)
        hardlink = copy_package(package, root, "hardlink")
        os.link(hardlink / BINARY, root / "extra-hardlink")
        install(empty, hardlink, ok=False)
        package_alias = root / "package-alias"
        package_alias.symlink_to(package, target_is_directory=True)
        install(empty, package_alias, ok=False)
        alias = root / "prefix-alias"
        alias.symlink_to(empty, target_is_directory=True)
        install(alias, ok=False)
        parent_alias = root / "parent-alias"
        parent_alias.symlink_to(root, target_is_directory=True)
        install(parent_alias / empty.name, ok=False)
        unsafe = private(root / "unsafe")
        unsafe.chmod(0o755)
        install(unsafe, ok=False)
        require(not list(empty.iterdir()) and not list(unsafe.iterdir()),
                "refusal created destination or staging")

        # Detect tampering after publication; verify never repairs or overwrites.
        other_binary = prefix_b / "homecloud-portable/bin" / BINARY
        with other_binary.open("ab") as stream:
            stream.write(b"post-install alteration")
        changed = digest(other_binary)
        cli("verify", "--prefix", prefix_b, *digest_pins, ok=False,
            contains=b"installed binary digest mismatch")
        require(digest(other_binary) == changed and digest(installed_binary) == binary_sha
                and digest(package / BINARY) == binary_sha and digest(package / MANIFEST) == manifest_sha,
                "verification altered data")
        cli("verify", "--prefix", prefix_a, *digest_pins)
        print("PASS: actual install commands, two prefixes, executable init/check")
        print("PASS: independent digest pins, collisions, tampering, links, private prefix and failure isolation")
    require(not root.exists(), "test fixture cleanup failed")
    print("PASS: no service started, credentials provided or distribution performed")


if __name__ == "__main__":
    try:
        main()
    except (OSError, RuntimeError, subprocess.SubprocessError, ValueError):
        print("FAIL: explicit local package test refused or prerequisite unavailable")
        raise SystemExit(1) from None
