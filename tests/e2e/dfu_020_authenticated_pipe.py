#!/usr/bin/env python3
"""Hosted Linux-only synthetic anonymous-pipe fixture. No user arguments."""
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
BRANCH = "test/syncforge-authenticated-pipe-163"
PREFIX = "sync_payload_bridge::"
NATIVE = "transfer::remote_restore::tests::sync_publication::authenticated_pipe::"


def check_host():
    if len(sys.argv) != 1 or sys.platform != "linux":
        raise RuntimeError("fixture requires hosted Linux and no arguments")
    for key, value in {
        "GITHUB_ACTIONS": "true", "RUNNER_OS": "Linux",
        "RUNNER_ENVIRONMENT": "github-hosted", "GITHUB_HEAD_REF": BRANCH,
        "GITHUB_BASE_REF": "dev", "GITHUB_EVENT_NAME": "pull_request",
        "GITHUB_REPOSITORY": "LylianMichel/DiskForge",
    }.items():
        if os.environ.get(key) != value:
            raise RuntimeError("fixture host/branch refused")


def binary(crate, cargo_options, target_name):
    manifest = ROOT / "crates" / crate / "Cargo.toml"
    result = subprocess.run(
        ["cargo", "+stable", "test", "--locked", "--manifest-path", str(manifest),
         *cargo_options, "--no-run", "--message-format=json"],
        cwd=ROOT, capture_output=True, timeout=600, check=False,
    )
    if result.returncode:
        # Cargo diagnostics can include paths; do not dump arbitrary streams.
        raise RuntimeError("locked fixture build failed")
    matches = set()
    for line in result.stdout.splitlines():
        try:
            event = json.loads(line)
        except (ValueError, UnicodeError):
            continue
        if (event.get("reason") == "compiler-artifact"
                and event.get("target", {}).get("name") == target_name
                and event.get("profile", {}).get("test")
                and event.get("executable")):
            matches.add(Path(event["executable"]).resolve())
    if len(matches) != 1:
        raise RuntimeError("fixture test executable ambiguous")
    selected = matches.pop()
    if not selected.is_relative_to(manifest.parent / "target") or not selected.is_file():
        raise RuntimeError("fixture executable outside expected target")
    return selected


def launch(binary_path, name, data_fd, commit_fd=None):
    if not (3 <= data_fd <= 1024) or (commit_fd is not None and not 3 <= commit_fd <= 1024):
        raise RuntimeError("invalid fixture descriptor")
    env = dict(os.environ)
    env.update({"DF_SYNC_PIPE_FIXTURE": "hosted-v1", "DF_SYNC_DATA_FD": str(data_fd)})
    env.pop("DF_SYNC_COMMIT_FD", None)
    inherited = [data_fd]
    if commit_fd is not None:
        env["DF_SYNC_COMMIT_FD"] = str(commit_fd)
        inherited.append(commit_fd)
    return subprocess.Popen(
        [str(binary_path), name, "--ignored", "--exact", "--test-threads=1"],
        cwd=ROOT, env=env, stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE, stderr=subprocess.PIPE, pass_fds=inherited,
    )


def success(process, expected):
    out, _ = process.communicate(timeout=90)
    if process.returncode != 0 or b"1 passed; 0 failed" not in out or expected.encode() not in out:
        raise RuntimeError("exact fixture test failed or was skipped")


def scenario(producer, consumer, producer_name, permit, expect_publish):
    fds = set()
    children = []

    def pipe():
        pair = os.pipe()
        fds.update(pair)
        return pair

    def close(fd):
        if fd in fds:
            os.close(fd)
            fds.remove(fd)

    try:
        read_data, write_data = pipe()
        read_commit, write_commit = pipe()
        consumer_name = NATIVE + (
            "dfu_020_verified_pipe_publishes_only_fixed_fixture" if expect_publish
            else "dfu_020_invalid_pipe_never_publishes"
        )
        receiver = launch(consumer, consumer_name, read_data, read_commit)
        children.append(receiver)
        close(read_data)
        close(read_commit)
        if producer_name is not None:
            exact = PREFIX + producer_name
            sender = launch(producer, exact, write_data)
            children.append(sender)
            close(write_data)
            success(sender, exact)
        else:
            close(write_data)
        # Separate anonymous one-byte supervisor signal, never payload or
        # runtime authority. Withheld unless exact producer completed.
        if permit and producer_name is not None:
            if os.write(write_commit, b"q") != 1:
                raise RuntimeError("fixture commit signal failed")
        close(write_commit)
        success(receiver, consumer_name)
    finally:
        for fd in list(fds):
            close(fd)
        for child in children:
            if child.poll() is None:
                child.kill()
                child.communicate(timeout=10)


def main():
    check_host()
    producer = binary(
        "diskforge-homecloud",
        ["--release", "--features", "loopback-server,loopback-client", "--test", "sync_pairing_tls"],
        "sync_pairing_tls",
    )
    consumer = binary("diskforge-native", ["--lib"], "diskforge_native")
    scenario(producer, consumer, "dfu_020_emit_authenticated_fixture", True, True)
    print("DFU_020 authenticated synthetic bytes: publication verified")
    scenario(producer, consumer, "dfu_020_emit_truncated_fixture", True, False)
    print("DFU_020 truncated authenticated fixture: no publication")
    scenario(producer, consumer, "dfu_020_refused_fixture_emits_nothing", False, False)
    print("DFU_020 missing owner grant: no publication")
    scenario(producer, consumer, None, False, False)
    print("DFU_020 absent producer: no publication")
    scenario(producer, consumer, "dfu_020_emit_authenticated_fixture", False, False)
    print("DFU_020 no supervisor success signal: no publication")


if __name__ == "__main__":
    main()
