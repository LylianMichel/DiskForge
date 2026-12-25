#!/usr/bin/env python3
"""Stage and exercise a Linux package in private synthetic directories only."""
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import stat
import subprocess
import tempfile

REPO = Path(__file__).resolve().parents[1]
CRATE = REPO / "crates/diskforge-homecloud"


class FixtureRefused(Exception):
    """Only fixed, source-defined assertion labels may be published."""


def require(condition, message):
    if not condition:
        raise FixtureRefused(message)


def digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def exclusive_copy(source, destination):
    with source.open("rb") as src:
        require(stat.S_ISREG(os.fstat(src.fileno()).st_mode), "nonregular binary")
        fd = os.open(destination, os.O_CREAT | os.O_EXCL | os.O_WRONLY | os.O_NOFOLLOW, 0o700)
        with os.fdopen(fd, "wb") as dst:
            shutil.copyfileobj(src, dst)


def command(args, cwd=REPO, env=None, timeout=600):
    return subprocess.run(args, cwd=cwd, env=env, stdin=subprocess.DEVNULL,
                          capture_output=True, timeout=timeout, check=False)


def checked(args):
    result = command(args)
    require(result.returncode == 0, "metadata command failed")
    return result.stdout.decode().strip()


def private_directory(path):
    path.mkdir(mode=0o700)
    require(stat.S_IMODE(path.stat().st_mode) == 0o700, "directory mode")


def main():
    require(platform.system() == "Linux", "Linux fixture only")
    require(os.geteuid() != 0, "do not run as root")
    require(checked(["git", "status", "--porcelain", "--untracked-files=normal"]) == "",
            "run from a clean committed source checkout")
    os.umask(0o077)
    with tempfile.TemporaryDirectory(prefix="df-homecloud-package-", dir="/tmp") as name:
        fixture = Path(name)
        stage, data, occupied, target = (fixture / part for part in
                                         ("stage", "data", "occupied", "target"))
        for directory in (stage, data, occupied, target):
            private_directory(directory)
        env = dict(os.environ, CARGO_TARGET_DIR=str(target), CARGO_INCREMENTAL="0")
        result = command(["cargo", "build", "--release", "--locked", "--offline",
                          "--no-default-features", "--manifest-path", str(CRATE / "Cargo.toml"),
                          "--bin", "homecloud-service"], env=env)
        require(result.returncode == 0, "locked offline build failed; see prerequisites")
        source = target / "release/homecloud-service"
        binary = stage / "homecloud-service"
        require(source.is_file() and not source.is_symlink(), "build artifact missing")
        exclusive_copy(source, binary)
        checksum = digest(binary)
        require(checksum == digest(source), "staged binary digest mismatch")
        try:
            exclusive_copy(source, binary)
        except FileExistsError:
            pass
        else:
            raise FixtureRefused("stage overwrite was accepted")
        require(digest(binary) == checksum, "stage overwritten")
        build = {
            "commit": checked(["git", "rev-parse", "HEAD"]),
            "tree": checked(["git", "rev-parse", "HEAD^{tree}"]),
            "lock_sha256": digest(CRATE / "Cargo.lock"),
            "executable_sha256": checksum,
            "platform": platform.machine(),
            "rustc": checked(["rustc", "--version"]),
            "cargo": checked(["cargo", "--version"]),
            "profile": "release", "features": [], "offline": True,
        }
        manifest = stage / "manifest.json"
        with manifest.open("x", encoding="utf-8") as file:
            json.dump(build, file, indent=2, sort_keys=True)
        require(stat.S_IMODE(binary.stat().st_mode) == 0o700, "binary mode")
        require(stat.S_IMODE(manifest.stat().st_mode) == 0o600, "manifest mode")

        def cli(args, status, message):
            out = command([str(binary), *map(str, args)], cwd=stage,
                          env={"PATH": "/usr/bin:/bin", "LANG": "C"}, timeout=30)
            output = out.stdout + out.stderr
            require((out.returncode == 0) == status and message in output, "CLI assertion")
            require(str(fixture).encode() not in output, "fixture path leaked")

        refused = b"HomeCloud command refused or unavailable."
        cli(["--help"], False, b"Commands: init ROOT")
        cli(["init", data], True, b"private store initialized.")
        cli(["init", data], False, refused)
        cli(["check", data], True, b"private store reopened and verified.")
        marker = occupied / "should-survive"
        marker.write_bytes(b"synthetic immutable marker")
        original = digest(marker)
        cli(["init", occupied], False, refused)
        require(list(occupied.iterdir()) == [marker] and digest(marker) == original,
                "existing directory modified")
        missing = fixture / "not-created"
        cli(["check", missing], False, refused)
        require(not missing.exists(), "missing directory created")
        cli(["unknown"], False, refused)
        require({p.name for p in data.iterdir()} == {"server.lock", "metadata.sqlite3", "blobs"},
                "unexpected store entries")
        require(not list((data / "blobs").iterdir()), "unexpected account or blob")
        for path in data.iterdir():
            mode = path.lstat().st_mode
            require(not stat.S_ISLNK(mode) and stat.S_IMODE(mode) ==
                    (0o700 if stat.S_ISDIR(mode) else 0o600), "store permissions")
        require(digest(binary) == checksum and json.loads(manifest.read_text()) == build,
                "staged package changed")
        print(json.dumps(build, sort_keys=True))
        print("PASS: staged binary, digest, no overwrite, private store, init/check/refusals")
    require(not fixture.exists(), "fixture cleanup")
    print("PASS: private fixture removed; no daemon, credentials or networking")


if __name__ == "__main__":
    try:
        main()
    except FixtureRefused as error:
        # The assertion labels above are static strings, never path/CLI data.
        print("FAIL: " + str(error))
        raise SystemExit(1) from None
    except (OSError, RuntimeError, subprocess.SubprocessError) as error:
        # Never print paths or subprocess output from external commands.
        print("FAIL: fixture refused or prerequisite unavailable (" + type(error).__name__ + ")")
        raise SystemExit(1) from None
