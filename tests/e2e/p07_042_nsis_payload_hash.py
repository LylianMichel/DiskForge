"""Derive the expected unsigned NSIS payload hash from the independent build EXE.

Tauri CLI 2.13.1 patches one bundle type marker during bundling and restores the
unpatched binary afterwards. We reproduce only this documented transformation
in memory, fail closed for absent/ambiguous markers or unexpected certificates,
and never read the installer or installed executable to derive its expected hash.
Source: https://github.com/tauri-apps/tauri/blob/tauri-cli-v2.13.1/crates/tauri-bundler/src/bundle.rs
"""
import argparse
import hashlib
import json
import pathlib
import struct

CLI_VERSION = "2.13.1"
RAW_MARKER = b"__TAURI_BUNDLE_TYPE_VAR_UNK"
NSIS_MARKER = b"__TAURI_BUNDLE_TYPE_VAR_NSS"
MACHINES = {"x86_64-pc-windows-msvc": 0x8664, "aarch64-pc-windows-msvc": 0xAA64}


def derive(raw, cli_version, target):
    if cli_version != CLI_VERSION or target not in MACHINES:
        raise ValueError("version CLI ou cible non revue")
    if len(raw) < 64 or raw[:2] != b"MZ":
        raise ValueError("MZ absent")
    pe, = struct.unpack_from("<I", raw, 0x3C)
    if pe < 64 or pe > len(raw) - 24 or raw[pe:pe + 4] != b"PE\0\0":
        raise ValueError("en-tête PE invalide")
    machine, = struct.unpack_from("<H", raw, pe + 4)
    optional_size, = struct.unpack_from("<H", raw, pe + 20)
    optional = pe + 24
    # Both locked architectures are PE32+; reject ambiguous/truncated headers.
    if machine != MACHINES[target] or optional_size < 152 or optional + optional_size > len(raw):
        raise ValueError("architecture ou en-tête optionnel PE incorrect")
    magic, = struct.unpack_from("<H", raw, optional)
    directories, = struct.unpack_from("<I", raw, optional + 108)
    cert_offset, cert_size = struct.unpack_from("<II", raw, optional + 112 + 8 * 4)
    if magic != 0x20B or directories < 5 or cert_offset != 0 or cert_size != 0:
        raise ValueError("binaire signé, certificat inattendu ou PE non conforme")
    if raw.count(RAW_MARKER) != 1 or len(RAW_MARKER) != len(NSIS_MARKER):
        raise ValueError("marqueur Tauri absent ou ambigu")
    offset = raw.index(RAW_MARKER)
    if offset < optional + optional_size:
        raise ValueError("marqueur inattendu dans les en-têtes PE")
    expected = raw[:offset] + NSIS_MARKER + raw[offset + len(RAW_MARKER):]
    if len(expected) != len(raw):
        raise ValueError("taille modifiée")
    return {
        "tauri_cli": cli_version,
        "app_sha256": hashlib.sha256(raw).hexdigest().upper(),
        "nsis_app_sha256": hashlib.sha256(expected).hexdigest().upper(),
        "app_size": len(raw),
        "bundle_marker_offset": offset,
        "bundle_transform": "tauri-2.13.1-UNK-to-NSS-once",
        "app_certificate_table_absent": True,
    }


def self_test():
    # A header-only synthetic fixture plus marker, never executable code.
    sample = bytearray(256)
    sample[:2] = b"MZ"
    struct.pack_into("<I", sample, 0x3C, 64)
    sample[64:68] = b"PE\0\0"
    struct.pack_into("<H", sample, 68, 0xAA64)
    struct.pack_into("<H", sample, 84, 152)
    struct.pack_into("<H", sample, 88, 0x20B)
    struct.pack_into("<I", sample, 196, 5)
    sample += RAW_MARKER
    raw = bytes(sample)
    target = "aarch64-pc-windows-msvc"
    result = derive(raw, CLI_VERSION, target)
    expected = raw[:-len(RAW_MARKER)] + NSIS_MARKER
    assert result["app_sha256"] == hashlib.sha256(raw).hexdigest().upper()
    assert result["nsis_app_sha256"] == hashlib.sha256(expected).hexdigest().upper()
    assert result["app_sha256"] != result["nsis_app_sha256"]
    assert result["bundle_marker_offset"] == 256 and result["app_size"] == len(raw)
    x64 = bytearray(raw)
    struct.pack_into("<H", x64, 68, 0x8664)
    assert derive(bytes(x64), CLI_VERSION, "x86_64-pc-windows-msvc")["app_size"] == len(raw)
    signed = bytearray(raw)
    struct.pack_into("<II", signed, 232, 280, 8)
    for data, version, arch in [
        (raw + RAW_MARKER, CLI_VERSION, target),
        (expected, CLI_VERSION, target),
        (signed, CLI_VERSION, target),
        (raw, "2.13.2", target),
        (raw, CLI_VERSION, "x86_64-pc-windows-msvc"),
    ]:
        try:
            derive(data, version, arch)
        except ValueError:
            pass
        else:
            raise AssertionError("entrée ambiguë ou non revue acceptée")
    assert hashlib.sha256(expected + b"tamper").hexdigest().upper() != result["nsis_app_sha256"]
    print("Self-test dérivation NSIS : OK, fixtures non exécutables uniquement")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--binary", type=pathlib.Path)
    parser.add_argument("--cli-version")
    parser.add_argument("--target")
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return
    if not (args.binary and args.cli_version and args.target):
        parser.error("--binary, --cli-version, --target requis")
    try:
        if args.binary.is_symlink() or not args.binary.is_file() or args.binary.stat().st_size > 256 * 1024 * 1024:
            raise ValueError("binaire ordinaire borné requis")
        print(json.dumps(derive(args.binary.read_bytes(), args.cli_version, args.target)))
    except (ValueError, OSError, struct.error) as error:
        parser.exit(1, f"REFUS : {error}\n")


if __name__ == "__main__":
    main()
