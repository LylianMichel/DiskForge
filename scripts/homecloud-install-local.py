#!/usr/bin/env python3
"""Explicit Linux HomeCloud package/build, install and verify; never starts a service."""

import argparse
import ctypes
import errno
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import platform
import re
import secrets
import shutil
import stat
import subprocess
import tarfile
import tempfile
from contextlib import contextmanager

ARTIFACT = "homecloud-package"
INSTALLATION = "homecloud-portable"
BINARY = "homecloud-service"
MANIFEST = "manifest.json"
LIMIT = 128 * 1024 * 1024
MANIFEST_LIMIT = 16384
DIR_FLAGS = os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW
FILE_FLAGS = os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK
FEATURES = ["loopback-server"]


class Refused(Exception):
    """Fixed diagnostic only; do not disclose names or paths."""


def require(condition, label):
    if not condition:
        raise Refused(label)


def sha(value):
    require(isinstance(value, str) and re.fullmatch(r"[0-9a-f]{64}", value),
            "expected SHA-256 must be lowercase hexadecimal")
    return value


def git_sha(value):
    require(isinstance(value, str) and re.fullmatch(r"[0-9a-f]{40}", value),
            "expected Git SHA must be a complete lowercase commit")
    return value


def canonical(obj):
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=True).encode("ascii")


def identity(meta):
    return meta.st_dev, meta.st_ino, meta.st_size, meta.st_mtime_ns, meta.st_ctime_ns


@contextmanager
def directory_path(path, private=True):
    # Anchor every component at its parent descriptor. Reject aliases and
    # symlinks, including symlink ancestors; never pass paths to extraction
    # or publication. /tmp is usable, but the selected prefix must be private.
    require(isinstance(path, str) and path.startswith("/") and path != "/",
            "absolute directory required")
    parts = path.split("/")[1:]
    require(all(p not in ("", ".", "..") for p in parts), "unclean directory path")
    fd = os.open("/", DIR_FLAGS)
    try:
        for part in parts:
            child = os.open(part, DIR_FLAGS, dir_fd=fd)
            os.close(fd)
            fd = child
        if private:
            check_private(fd)
        yield fd
    finally:
        os.close(fd)


def check_private(fd):
    meta = os.fstat(fd)
    require(stat.S_ISDIR(meta.st_mode) and meta.st_uid == os.geteuid()
            and stat.S_IMODE(meta.st_mode) == 0o700, "private directory mode 0700 required")


@contextmanager
def child_dir(fd, name):
    child = os.open(name, DIR_FLAGS, dir_fd=fd)
    try:
        check_private(child)
        yield child
    finally:
        os.close(child)


@contextmanager
def regular(fd, name, mode, limit):
    file_fd = os.open(name, FILE_FLAGS, dir_fd=fd)
    try:
        meta = os.fstat(file_fd)
        require(stat.S_ISREG(meta.st_mode) and meta.st_uid == os.geteuid()
                and meta.st_nlink == 1 and stat.S_IMODE(meta.st_mode) == mode
                and 0 < meta.st_size <= limit, "unsafe package file")
        yield file_fd, meta
    finally:
        os.close(file_fd)


def contents(fd, meta, limit):
    os.lseek(fd, 0, os.SEEK_SET)
    result = bytearray()
    while len(result) <= limit:
        chunk = os.read(fd, min(65536, limit + 1 - len(result)))
        if not chunk:
            break
        result.extend(chunk)
    require(len(result) == meta.st_size and len(result) <= limit
            and identity(os.fstat(fd)) == identity(meta), "input changed during read")
    return bytes(result)


def digest_regular(fd, meta, destination=None):
    """Hash from the opened descriptor; if copying, hash the copied bytes."""
    os.lseek(fd, 0, os.SEEK_SET)
    h = hashlib.sha256()
    remaining = meta.st_size
    while remaining:
        block = os.read(fd, min(65536, remaining))
        require(block, "input truncated")
        if destination is not None:
            view = memoryview(block)
            while view:
                written = os.write(destination, view)
                require(written > 0, "write failed")
                view = view[written:]
        h.update(block)
        remaining -= len(block)
    require(not os.read(fd, 1) and identity(os.fstat(fd)) == identity(meta),
            "input changed during copy or verification")
    return h.hexdigest()


def new_file(fd, name, mode):
    return os.open(name, os.O_CREAT | os.O_EXCL | os.O_WRONLY | os.O_NOFOLLOW, mode, dir_fd=fd)


def write_new(fd, name, data, mode):
    out = new_file(fd, name, mode)
    try:
        view = memoryview(data)
        while view:
            written = os.write(out, view)
            require(written > 0, "write failed")
            view = view[written:]
        os.fsync(out)
    finally:
        os.close(out)


def validate_manifest(raw, expected):
    require(hashlib.sha256(raw).hexdigest() == sha(expected.manifest_sha256),
            "manifest digest mismatch")
    try:
        obj = json.loads(raw)
    except (ValueError, UnicodeError, RecursionError):
        raise Refused("malformed manifest") from None
    require(isinstance(obj, dict) and set(obj) == {
        "schema", "commit", "tree", "lock_sha256", "executable_sha256",
        "executable_bytes", "platform", "rustc", "cargo", "profile", "features", "offline"
    } and raw == canonical(obj), "manifest schema or canonical form mismatch")
    require(type(obj["schema"]) is int and obj["schema"] == 1
            and obj["commit"] == git_sha(expected.commit)
            and git_sha(obj["tree"])
            and obj["lock_sha256"] == sha(expected.lock_sha256)
            and obj["executable_sha256"] == sha(expected.binary_sha256)
            and type(obj["executable_bytes"]) is int and 0 < obj["executable_bytes"] <= LIMIT
            and obj["platform"] == platform.machine() and obj["profile"] == "release"
            and obj["features"] == FEATURES and obj["offline"] is True,
            "manifest build identity mismatch")
    for key in ("rustc", "cargo"):
        require(isinstance(obj[key], str) and len(obj[key]) <= 200
                and re.fullmatch(r"[ -~]+", obj[key]), "invalid toolchain metadata")
    return obj


def check_entries(fd, names):
    require(set(os.listdir(fd)) == set(names), "unexpected package or installation entries")


def check_package(fd, expected):
    check_entries(fd, [BINARY, MANIFEST])
    with regular(fd, MANIFEST, 0o600, MANIFEST_LIMIT) as (mf, meta):
        raw = contents(mf, meta, MANIFEST_LIMIT)
    obj = validate_manifest(raw, expected)
    with regular(fd, BINARY, 0o700, LIMIT) as (bf, meta):
        require(meta.st_size == obj["executable_bytes"]
                and digest_regular(bf, meta) == obj["executable_sha256"], "binary digest mismatch")
    return raw, obj


def check_install(prefix, expected):
    with child_dir(prefix, INSTALLATION) as installed:
        check_entries(installed, ["bin", "share"])
        with child_dir(installed, "share") as share:
            check_entries(share, [MANIFEST])
            with regular(share, MANIFEST, 0o600, MANIFEST_LIMIT) as (mf, meta):
                raw = contents(mf, meta, MANIFEST_LIMIT)
        obj = validate_manifest(raw, expected)
        with child_dir(installed, "bin") as bin_dir:
            check_entries(bin_dir, [BINARY])
            with regular(bin_dir, BINARY, 0o700, LIMIT) as (bf, meta):
                require(meta.st_size == obj["executable_bytes"]
                        and digest_regular(bf, meta) == obj["executable_sha256"],
                        "installed binary digest mismatch")


def require_absent(parent, name):
    try:
        os.stat(name, dir_fd=parent, follow_symlinks=False)
    except FileNotFoundError:
        return
    raise Refused("destination already exists")


def publish(parent, staging, destination):
    rename = getattr(ctypes.CDLL(None, use_errno=True), "renameat2", None)
    require(rename is not None, "atomic no-replace unavailable")
    rename.argtypes = [ctypes.c_int, ctypes.c_char_p, ctypes.c_int,
                       ctypes.c_char_p, ctypes.c_uint]
    rename.restype = ctypes.c_int
    if rename(parent, os.fsencode(staging), parent, os.fsencode(destination), 1) != 0:
        if ctypes.get_errno() == errno.EEXIST:
            raise Refused("destination already exists")
        raise Refused("atomic no-replace refused")
    # After rename, a crash may still require inspection. Never overwrite.


def remove_if_present(fd, name):
    try:
        os.unlink(name, dir_fd=fd)
    except FileNotFoundError:
        pass


@contextmanager
def staging_directory(parent, destination, installed):
    require_absent(parent, destination)
    name = ".homecloud-stage-" + secrets.token_hex(16)
    os.mkdir(name, 0o700, dir_fd=parent)
    fd = os.open(name, DIR_FLAGS, dir_fd=parent)
    complete = False
    try:
        check_private(fd)
        yield fd
        meta = os.fstat(fd)
        observed = os.stat(name, dir_fd=parent, follow_symlinks=False)
        require((meta.st_dev, meta.st_ino) == (observed.st_dev, observed.st_ino),
                "staging directory changed")
        os.fsync(fd)
        publish(parent, name, destination)
        complete = True
        os.fsync(parent)
    finally:
        try:
            if not complete:
                # Only names created by this invocation, on the pinned fd.
                # No recursive deletion, no symlink descent and no forced cleanup.
                if installed:
                    for part, file in (("bin", BINARY), ("share", MANIFEST)):
                        try:
                            with child_dir(fd, part) as sub:
                                remove_if_present(sub, file)
                            os.rmdir(part, dir_fd=fd)
                        except FileNotFoundError:
                            pass
                else:
                    remove_if_present(fd, MANIFEST)
                    remove_if_present(fd, BINARY)
                observed = os.stat(name, dir_fd=parent, follow_symlinks=False)
                meta = os.fstat(fd)
                require((meta.st_dev, meta.st_ino) == (observed.st_dev, observed.st_ino),
                        "staging directory changed; inspect manually")
                os.rmdir(name, dir_fd=parent)
        finally:
            os.close(fd)


def install(args):
    with directory_path(args.package) as package, directory_path(args.prefix) as parent:
        p, q = os.fstat(package), os.fstat(parent)
        require((p.st_dev, p.st_ino) != (q.st_dev, q.st_ino), "package and prefix must be distinct")
        raw, obj = check_package(package, args)
        with staging_directory(parent, INSTALLATION, True) as stage:
            os.mkdir("bin", 0o700, dir_fd=stage)
            os.mkdir("share", 0o700, dir_fd=stage)
            with child_dir(stage, "bin") as bin_dir, child_dir(stage, "share") as share:
                with regular(package, BINARY, 0o700, LIMIT) as (bf, meta):
                    out = new_file(bin_dir, BINARY, 0o700)
                    try:
                        require(meta.st_size == obj["executable_bytes"]
                                and digest_regular(bf, meta, out) == args.binary_sha256,
                                "package changed before copy")
                        os.fsync(out)
                    finally:
                        os.close(out)
                write_new(share, MANIFEST, raw, 0o600)
                # Independent readback of installed staging bytes.
                with regular(bin_dir, BINARY, 0o700, LIMIT) as (bf, meta):
                    require(digest_regular(bf, meta) == args.binary_sha256, "copy digest mismatch")
                with regular(share, MANIFEST, 0o600, MANIFEST_LIMIT) as (mf, meta):
                    validate_manifest(contents(mf, meta, MANIFEST_LIMIT), args)
                os.fsync(bin_dir)
                os.fsync(share)
        check_install(parent, args)
    print("PASS: verified local installation (no service started)")


def verify(args):
    with directory_path(args.prefix) as parent:
        check_install(parent, args)
    print("PASS: installed bytes and metadata verified")


def capture(command, cwd=None, env=None, timeout=30):
    result = subprocess.run(command, cwd=cwd, env=env, stdin=subprocess.DEVNULL,
                            capture_output=True, check=False, timeout=timeout)
    require(result.returncode == 0, "build prerequisite or command refused")
    return result.stdout.decode("utf-8").strip()


def extract_tree(source, commit, dest, env):
    # Only the content of the exact committed tree, not ignored/untracked
    # files. Explicit regular-file/dir extraction; never extract links/devices.
    command = ["git", "-C", source, "archive", "--format=tar", commit]
    with tempfile.TemporaryFile() as archive:
        result = subprocess.run(command, stdout=archive, stderr=subprocess.PIPE,
                                stdin=subprocess.DEVNULL, env=env, timeout=60, check=False)
        require(result.returncode == 0, "source archive refused")
        require(archive.tell() <= 256 * 1024 * 1024, "source archive too large")
        archive.seek(0)
        with tarfile.open(fileobj=archive, mode="r:") as entries:
            count = 0
            total = 0
            for entry in entries:
                count += 1
                path = PurePosixPath(entry.name)
                require(count <= 20000 and entry.name and not path.is_absolute()
                        and all(p not in ("", ".", "..") for p in entry.name.rstrip("/").split("/"))
                        and "\\" not in entry.name, "unsafe source entry")
                target = dest.joinpath(*path.parts)
                if entry.isdir():
                    target.mkdir(mode=0o700, parents=True, exist_ok=True)
                else:
                    require(entry.isfile(), "unsupported source link or file type")
                    total += entry.size
                    require(total <= 256 * 1024 * 1024, "source tree too large")
                    target.parent.mkdir(mode=0o700, parents=True, exist_ok=True)
                    stream = entries.extractfile(entry)
                    require(stream is not None, "missing source data")
                    with stream, target.open("xb") as out:
                        shutil.copyfileobj(stream, out)
                    if entry.mode & 0o111:
                        target.chmod(0o700)


def file_digest(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def build(args):
    commit, lock_sha = git_sha(args.commit), sha(args.lock_sha256)
    with directory_path(args.output) as parent:
        require_absent(parent, ARTIFACT)
        # Trusted, already available compiler and dependency cache. Do not
        # download toolchains, or inherit arbitrary compiler wrappers/flags.
        env = dict(os.environ)
        for key in list(env):
            if key in {"RUSTC", "RUSTC_WRAPPER", "RUSTC_WORKSPACE_WRAPPER", "RUSTFLAGS",
                       "CARGO_ENCODED_RUSTFLAGS", "RUSTDOC", "RUSTDOCFLAGS"} or key.startswith(
                       ("CARGO_BUILD_", "CARGO_TARGET_", "CARGO_PROFILE_", "GIT_")):
                env.pop(key)
        env.update(CARGO_NET_OFFLINE="true", CARGO_INCREMENTAL="0")
        env.update(RUSTUP_AUTO_INSTALL="0")
        require(capture(["git", "-C", args.source, "rev-parse", "HEAD"], env=env) == commit,
                "source commit mismatch")
        tree = git_sha(capture(["git", "-C", args.source, "rev-parse", "HEAD^{tree}"], env=env))
        require(not capture(["git", "-C", args.source, "status", "--porcelain",
                             "--untracked-files=normal"], env=env), "source checkout is not clean")
        rustc = capture(["rustc", "--version"], env=env)
        cargo = capture(["cargo", "--version"], env=env)
        require(rustc == args.rustc and cargo == args.cargo, "compiler version mismatch")
        with tempfile.TemporaryDirectory(prefix="df-homecloud-local-build-") as work:
            checkout = Path(work) / "source"
            checkout.mkdir(mode=0o700)
            extract_tree(args.source, commit, checkout, env)
            crate = checkout / "crates/diskforge-homecloud"
            require(file_digest(crate / "Cargo.lock") == lock_sha, "lockfile mismatch")
            target = Path(work) / "target"
            env["CARGO_TARGET_DIR"] = str(target)
            capture(["cargo", "build", "--release", "--locked", "--offline",
                     "--no-default-features", "--features", ",".join(FEATURES),
                     "--manifest-path", str(crate / "Cargo.toml"), "--bin", BINARY],
                    cwd=checkout, env=env, timeout=600)
            require(file_digest(crate / "Cargo.lock") == lock_sha, "lockfile changed")
            source = target / "release" / BINARY
            # This file was created inside a fresh private build directory.
            meta = source.lstat()
            require(stat.S_ISREG(meta.st_mode) and 0 < meta.st_size <= LIMIT, "missing build output")
            fd = os.open(source, FILE_FLAGS)
            try:
                meta = os.fstat(fd)
                require(stat.S_ISREG(meta.st_mode) and meta.st_uid == os.geteuid()
                        and 0 < meta.st_size <= LIMIT, "unsafe build artifact")
                with staging_directory(parent, ARTIFACT, False) as stage:
                    out = new_file(stage, BINARY, 0o700)
                    try:
                        binary_digest = digest_regular(fd, meta, out)
                        os.fsync(out)
                    finally:
                        os.close(out)
                    manifest = canonical({
                        "schema": 1, "commit": commit, "tree": tree, "lock_sha256": lock_sha,
                        "executable_sha256": binary_digest, "executable_bytes": meta.st_size,
                        "platform": platform.machine(), "rustc": rustc, "cargo": cargo,
                        "profile": "release", "features": FEATURES, "offline": True
                    })
                    write_new(stage, MANIFEST, manifest, 0o600)
                    with regular(stage, BINARY, 0o700, LIMIT) as (bf, after):
                        require(digest_regular(bf, after) == binary_digest, "staged binary changed")
            finally:
                os.close(fd)
    print("PASS: locked offline service package; no service started")
    print("commit=" + commit)
    print("lock_sha256=" + lock_sha)
    print("binary_sha256=" + binary_digest)
    print("manifest_sha256=" + hashlib.sha256(manifest).hexdigest())


def parse():
    cli = argparse.ArgumentParser(description=__doc__)
    sub = cli.add_subparsers(dest="command", required=True)
    b = sub.add_parser("build")
    b.add_argument("--source", required=True)
    b.add_argument("--output", required=True)
    b.add_argument("--rustc", required=True)
    b.add_argument("--cargo", required=True)
    b.add_argument("--commit", required=True)
    b.add_argument("--lock-sha256", required=True)
    for name in ("install", "verify"):
        p = sub.add_parser(name)
        p.add_argument("--prefix", required=True)
        p.add_argument("--commit", required=True)
        p.add_argument("--lock-sha256", required=True)
        p.add_argument("--binary-sha256", required=True)
        p.add_argument("--manifest-sha256", required=True)
        if name == "install":
            p.add_argument("--package", required=True)
            p.add_argument("--confirm-private-install", action="store_true", required=True)
    return cli.parse_args()


if __name__ == "__main__":
    try:
        require(platform.system() == "Linux" and os.geteuid() != 0, "Linux non-root only")
        args = parse()
        os.umask(0o077)
        {"build": build, "install": install, "verify": verify}[args.command](args)
    except (Refused, OSError, UnicodeError, subprocess.SubprocessError, tarfile.TarError) as error:
        # Never disclose paths, child output or any values in exceptions.
        print("FAIL: " + (str(error) if isinstance(error, Refused) else "operation refused or unavailable"))
        raise SystemExit(1) from None
