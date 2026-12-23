"""Read-only preflight of an explicitly chosen release artifact; never executes it.

Check a separately recorded SHA-256 from the authorized CI run. A matching digest
detects changes relative to that digest, not authenticity or safe installation.
MSI architecture and NSIS payload architecture must be checked in the clean VM.
"""
import argparse
import hashlib
import pathlib
import struct
import tempfile

MACHINES = {0x014C: "x86", 0x8664: "x64", 0xAA64: "arm64"}
OLE = bytes.fromhex("D0CF11E0A1B11AE1")


def inspect(path, expected, kind, expected_arch=None):
    if path.is_symlink() or not path.is_file():
        raise ValueError("un fichier ordinaire est requis")
    if len(expected) != 64 or any(c not in "0123456789abcdefABCDEF" for c in expected):
        raise ValueError("SHA-256 attendu invalide")
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
        if digest.hexdigest() != expected.lower():
            raise ValueError("empreinte SHA-256 différente")
        handle.seek(0)
        header = handle.read(64)
        if kind == "msi":
            if path.suffix.lower() != ".msi" or not header.startswith(OLE):
                raise ValueError("conteneur MSI/OLE non reconnu")
            return "MSI/OLE, architecture du contenu et installation à valider dans la VM"
        if path.suffix.lower() != ".exe" or len(header) < 64 or header[:2] != b"MZ":
            raise ValueError("en-tête MZ absent")
        offset, = struct.unpack_from("<I", header, 0x3C)
        if offset < 64 or offset > handle.seek(0, 2) - 6:
            raise ValueError("offset PE invalide")
        handle.seek(offset)
        pe = handle.read(6)
        if len(pe) != 6 or pe[:4] != b"PE\0\0":
            raise ValueError("signature PE absente")
        machine, = struct.unpack_from("<H", pe, 4)
        arch = MACHINES.get(machine)
        if not arch:
            raise ValueError("architecture PE inconnue")
        if kind == "app" and arch != expected_arch:
            raise ValueError("architecture de l'exécutable DiskForge différente")
        if kind == "setup":
            return f"bootstrap EXE {arch} ; architecture du contenu à valider dans la VM"
        return f"exécutable PE {arch}"


def self_test():
    # Header-only artificial sample; no executable code, no real installer.
    with tempfile.TemporaryDirectory(prefix="diskforge-P07-042-") as directory:
        path = pathlib.Path(directory) / "fixture.exe"
        data = bytearray(80)
        data[:2] = b"MZ"
        struct.pack_into("<I", data, 0x3C, 64)
        data[64:68] = b"PE\0\0"
        struct.pack_into("<H", data, 68, 0xAA64)
        path.write_bytes(data)
        digest = hashlib.sha256(data).hexdigest()
        assert inspect(path, digest, "app", "arm64") == "exécutable PE arm64"
        for wrong_hash, arch in [("0" * 64, "arm64"), (digest, "x64")]:
            try:
                inspect(path, wrong_hash, "app", arch)
            except ValueError:
                pass
            else:
                raise AssertionError("une entrée invalide a été acceptée")
        assert "bootstrap" in inspect(path, digest, "setup")
        path = pathlib.Path(directory) / "fixture.msi"
        path.write_bytes(OLE)
        assert "MSI/OLE" in inspect(path, hashlib.sha256(OLE).hexdigest(), "msi")
    print("Self-test sur en-têtes fictifs : OK (aucun installateur exécuté)")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("--artifact", type=pathlib.Path)
    parser.add_argument("--sha256")
    parser.add_argument("--kind", choices=("app", "setup", "msi"))
    parser.add_argument("--architecture", choices=("x64", "arm64"))
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return
    if not (args.artifact and args.sha256 and args.kind):
        parser.error("--artifact, --sha256 et --kind requis")
    if args.kind == "app" and not args.architecture:
        parser.error("--architecture requise pour l’exécutable final")
    try:
        result = inspect(args.artifact, args.sha256, args.kind, args.architecture)
    except (ValueError, OSError) as exc:
        parser.exit(1, f"REFUS : {exc}\n")
    print(f"SHA-256 concordant ; {result}. Aucun lancement effectué.")


if __name__ == "__main__":
    main()
