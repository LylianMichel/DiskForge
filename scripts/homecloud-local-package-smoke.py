#!/usr/bin/env python3
"""Stage, install and exercise a Linux package in private synthetic directories only."""
import ctypes
import errno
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
    with os.fdopen(os.open(path, os.O_RDONLY | os.O_NOFOLLOW), "rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def exclusive_copy(source, destination, mode=0o700):
    with os.fdopen(os.open(source, os.O_RDONLY | os.O_NOFOLLOW), "rb") as src:
        require(stat.S_ISREG(os.fstat(src.fileno()).st_mode), "nonregular binary")
        fd = os.open(destination, os.O_CREAT | os.O_EXCL | os.O_WRONLY | os.O_NOFOLLOW, mode)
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


PORTABLE_NAME = "homecloud-portable"
MANIFEST_LIMIT = 16384
RENAME_NOREPLACE = 1


def private_existing_directory(path):
    meta = path.lstat()
    require(stat.S_ISDIR(meta.st_mode) and meta.st_uid == os.geteuid()
            and stat.S_IMODE(meta.st_mode) == 0o700, "private directory required")


def private_regular(path, mode):
    meta = path.lstat()
    require(stat.S_ISREG(meta.st_mode) and meta.st_uid == os.geteuid()
            and stat.S_IMODE(meta.st_mode) == mode and meta.st_nlink == 1,
            "private regular package file required")


def manifest_matches(path, expected):
    private_regular(path, 0o600)
    with os.fdopen(os.open(path, os.O_RDONLY | os.O_NOFOLLOW), "rb") as stream:
        raw = stream.read(MANIFEST_LIMIT + 1)
    require(len(raw) <= MANIFEST_LIMIT, "manifest limit exceeded")
    canonical = json.dumps(expected, indent=2, sort_keys=True).encode("utf-8")
    require(raw == canonical, "manifest mismatch")


def validate_stage(stage, expected):
    private_existing_directory(stage)
    require({p.name for p in stage.iterdir()} == {"homecloud-service", "manifest.json"},
            "unexpected package layout")
    private_regular(stage / "homecloud-service", 0o700)
    manifest_matches(stage / "manifest.json", expected)
    require(digest(stage / "homecloud-service") == expected["executable_sha256"],
            "package digest mismatch")


def validate_installed(destination, expected):
    private_existing_directory(destination)
    require({p.name for p in destination.iterdir()} == {"bin", "share"},
            "unexpected installed layout")
    bin_dir, share = destination / "bin", destination / "share"
    private_existing_directory(bin_dir)
    private_existing_directory(share)
    require({p.name for p in bin_dir.iterdir()} == {"homecloud-service"}
            and {p.name for p in share.iterdir()} == {"manifest.json"},
            "unexpected installed entries")
    binary = bin_dir / "homecloud-service"
    private_regular(binary, 0o700)
    manifest_matches(share / "manifest.json", expected)
    require(digest(binary) == expected["executable_sha256"], "installed digest mismatch")
    return binary


def publish_noreplace(prefix_fd, staging_name):
    # Linux renameat2 with RENAME_NOREPLACE is atomic on a supporting FS.
    # No check-then-rename or replacement fallback on unsupported systems.
    rename = getattr(ctypes.CDLL(None, use_errno=True), "renameat2", None)
    require(rename is not None, "atomic no-replace unavailable")
    rename.argtypes = [ctypes.c_int, ctypes.c_char_p, ctypes.c_int,
                       ctypes.c_char_p, ctypes.c_uint]
    rename.restype = ctypes.c_int
    if rename(prefix_fd, os.fsencode(staging_name), prefix_fd,
              PORTABLE_NAME.encode(), RENAME_NOREPLACE) != 0:
        if ctypes.get_errno() == errno.EEXIST:
            raise FixtureRefused("portable destination already exists")
        raise FixtureRefused("atomic no-replace refused or unavailable")


def install_portable(stage, prefix, expected):
    # Internal fixture only: caller has allocated every path inside its
    # own synthetic private directory. No CLI path or system install.
    validate_stage(stage, expected)
    private_existing_directory(prefix)
    fd = os.open(prefix, os.O_DIRECTORY | os.O_NOFOLLOW | os.O_RDONLY)
    try:
        meta = os.fstat(fd)
        observed = prefix.lstat()
        require(stat.S_IMODE(meta.st_mode) == 0o700 and meta.st_uid == os.geteuid()
                and (meta.st_dev, meta.st_ino) == (observed.st_dev, observed.st_ino),
                "private prefix descriptor required")
        with tempfile.TemporaryDirectory(prefix=".install-", dir=prefix) as name:
            staging = Path(name)
            private_directory(staging / "bin")
            private_directory(staging / "share")
            exclusive_copy(stage / "homecloud-service", staging / "bin/homecloud-service")
            exclusive_copy(stage / "manifest.json", staging / "share/manifest.json", 0o600)
            validate_installed(staging, expected)
            publish_noreplace(fd, staging.name)
        destination = prefix / PORTABLE_NAME
        return validate_installed(destination, expected)
    finally:
        os.close(fd)


def expect_install_refusal(operation, label):
    try:
        operation()
    except FixtureRefused as error:
        require(str(error) == label, "unexpected installation refusal")
    else:
        raise FixtureRefused("unsafe installation unexpectedly accepted")


def exercise_install_contract(fixture, stage, build):
    # Two independent private prefixes, same verified package, equal
    # installed bytes/layout. This is not a second compilation.
    first, second, blocked, invalid, linked = (fixture / part for part in
                                              ("portable-a", "portable-b", "occupied-prefix",
                                               "invalid-prefix", "linked-prefix"))
    for prefix in (first, second, blocked, invalid, linked):
        private_directory(prefix)
    a = install_portable(stage, first, build)
    b = install_portable(stage, second, build)
    require(a != b and digest(a) == digest(b) == build["executable_sha256"],
            "installed binaries differ")
    require((a.parent.parent / "share/manifest.json").read_bytes()
            == (b.parent.parent / "share/manifest.json").read_bytes(),
            "installed manifests differ")
    expect_install_refusal(lambda: install_portable(stage, first, build),
                           "portable destination already exists")
    validate_installed(first / PORTABLE_NAME, build)

    occupied = blocked / PORTABLE_NAME
    private_directory(occupied)
    marker = occupied / "should-survive"
    marker.write_bytes(b"synthetic immutable marker")
    expect_install_refusal(lambda: install_portable(stage, blocked, build),
                           "portable destination already exists")
    require(list(occupied.iterdir()) == [marker]
            and marker.read_bytes() == b"synthetic immutable marker",
            "existing installation modified")
    require({p.name for p in blocked.iterdir()} == {PORTABLE_NAME},
            "failed install left private staging")
    link = linked / PORTABLE_NAME
    link.symlink_to(stage, target_is_directory=True)
    expect_install_refusal(lambda: install_portable(stage, linked, build),
                           "portable destination already exists")
    require(link.is_symlink() and link.readlink() == stage
            and {p.name for p in linked.iterdir()} == {PORTABLE_NAME},
            "existing installation link modified")
    validate_stage(stage, build)

    bad_stage = fixture / "tampered-package"
    private_directory(bad_stage)
    exclusive_copy(stage / "homecloud-service", bad_stage / "homecloud-service")
    exclusive_copy(stage / "manifest.json", bad_stage / "manifest.json", 0o600)
    with (bad_stage / "homecloud-service").open("ab") as stream:
        stream.write(b"synthetic corruption")
    expect_install_refusal(lambda: install_portable(bad_stage, invalid, build),
                           "package digest mismatch")
    (bad_stage / "manifest.json").write_text(json.dumps(build), encoding="utf-8")
    expect_install_refusal(lambda: install_portable(bad_stage, invalid, build),
                           "manifest mismatch")
    (bad_stage / "homecloud-service").unlink()
    (bad_stage / "homecloud-service").symlink_to(stage / "homecloud-service")
    expect_install_refusal(lambda: install_portable(bad_stage, invalid, build),
                           "private regular package file required")
    require(not list(invalid.iterdir()), "invalid package wrote to destination")
    require({p.name for p in first.iterdir()} == {PORTABLE_NAME}
            and {p.name for p in second.iterdir()} == {PORTABLE_NAME},
            "unexpected install leftovers")
    return a, b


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

        installed_a, installed_b = exercise_install_contract(fixture, stage, build)

        def cli(args, status, message, executable=installed_a):
            out = command([str(executable), *map(str, args)], cwd=executable.parent,
                          env={"PATH": "/usr/bin:/bin", "LANG": "C"}, timeout=30)
            output = out.stdout + out.stderr
            require((out.returncode == 0) == status and message in output, "CLI assertion")
            require(str(fixture).encode() not in output, "fixture path leaked")

        refused = b"HomeCloud command refused or unavailable."
        cli(["--help"], False, b"Commands: init ROOT")
        cli(["--help"], False, b"Commands: init ROOT", installed_b)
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
        validate_installed(installed_a.parent.parent, build)
        validate_installed(installed_b.parent.parent, build)
        print(json.dumps(build, sort_keys=True))
        print("PASS: verified portable install, identical two prefixes, atomic no-replace, tamper/symlink refusals")
        print("PASS: installed binary, digest, no overwrite, private store, init/check/refusals")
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
