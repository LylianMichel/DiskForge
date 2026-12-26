"""Diagnostic Linux uniquement, fichiers synthétiques privés.

Démontre pourquoi une vérification d'identité puis une ouverture SQLite
par chemin ne constituent pas une capacité. Ce n'est pas un VFS sécurisé,
ni un test de production de rusqlite ou de Windows. Aucun accès hors fixture.
"""
import ctypes
import ctypes.util
from contextlib import closing
import os
from pathlib import Path
import sqlite3
import stat
import sys
import tempfile
import unittest

NAME = "homecloud-restore-journal.sqlite3"
SIDECARS = ("-journal", "-wal", "-shm")
SQLITE_OPEN_READWRITE = 0x00000002
SQLITE_OPEN_NOFOLLOW = 0x01000000


class SQLiteNoFollow:
    """Vrai SQLite C, drapeaux identiques au constructeur Rust de fixture."""

    def __init__(self, path):
        library = ctypes.util.find_library("sqlite3")
        if not library:
            raise RuntimeError("SQLite C local indisponible")
        self.lib = ctypes.CDLL(library)
        self.lib.sqlite3_open_v2.argtypes = (
            ctypes.c_char_p, ctypes.POINTER(ctypes.c_void_p), ctypes.c_int,
            ctypes.c_char_p,
        )
        self.lib.sqlite3_open_v2.restype = ctypes.c_int
        self.lib.sqlite3_exec.argtypes = (
            ctypes.c_void_p, ctypes.c_char_p, ctypes.c_void_p,
            ctypes.c_void_p, ctypes.c_void_p,
        )
        self.lib.sqlite3_exec.restype = ctypes.c_int
        self.lib.sqlite3_close.argtypes = (ctypes.c_void_p,)
        self.lib.sqlite3_close.restype = ctypes.c_int
        self.db = ctypes.c_void_p()
        self.status = self.lib.sqlite3_open_v2(
            os.fsencode(path), ctypes.byref(self.db),
            SQLITE_OPEN_READWRITE | SQLITE_OPEN_NOFOLLOW, None,
        )

    def close(self):
        if self.db:
            status = self.lib.sqlite3_close(self.db)
            self.db = ctypes.c_void_p()
            if status != 0:
                raise RuntimeError(f"SQLite close code={status}")

    def __enter__(self):
        return self

    def __exit__(self, *_):
        self.close()

    def exec(self, sql):
        if self.status:
            raise RuntimeError(f"SQLite ouverture code={self.status}")
        code = self.lib.sqlite3_exec(
            self.db, sql.encode("ascii"), None, None, None,
        )
        if code:
            raise RuntimeError(f"SQLite exec code={code}")


def identity(st):
    return st.st_dev, st.st_ino


def snapshot(root, root_fd, db_fd):
    """Observation bornée, pas de garantie contre substitution après appel."""
    try:
        anchored = os.fstat(root_fd)
        named_root = os.stat(root, follow_symlinks=False)
        held = os.fstat(db_fd)
        named_db = os.stat(NAME, dir_fd=root_fd, follow_symlinks=False)
        if (
            not stat.S_ISDIR(named_root.st_mode)
            or identity(anchored) != identity(named_root)
            or stat.S_IMODE(anchored.st_mode) != 0o700
            or not stat.S_ISREG(named_db.st_mode)
            or identity(held) != identity(named_db)
            or held.st_nlink != 1
            or named_db.st_nlink != 1
            or stat.S_IMODE(held.st_mode) != 0o600
        ):
            return False
        for suffix in SIDECARS:
            try:
                os.stat(NAME + suffix, dir_fd=root_fd, follow_symlinks=False)
            except FileNotFoundError:
                continue
            return False
        return True
    except OSError:
        return False


class BoundaryFixture(unittest.TestCase):
    def setUp(self):
        if not sys.platform.startswith("linux") or not hasattr(os, "O_NOFOLLOW"):
            self.skipTest("Diagnostic Linux/Unix uniquement")
        self.temp = tempfile.TemporaryDirectory(prefix="df-remote-journal-diagnostic-")
        self.addCleanup(self.temp.cleanup)
        self.parent = Path(self.temp.name)
        self.root = self.parent / "app"
        self.root.mkdir(mode=0o700)
        self.root_fd = os.open(self.root, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
        self.addCleanup(os.close, self.root_fd)
        self.db_fd = os.open(
            NAME, os.O_RDWR | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW,
            0o600, dir_fd=self.root_fd,
        )
        self.addCleanup(os.close, self.db_fd)
        self.db_path = self.root / NAME
        self.assertTrue(snapshot(self.root, self.root_fd, self.db_fd))

    @staticmethod
    def create_empty(path):
        fd = os.open(path, os.O_RDWR | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW, 0o600)
        os.close(fd)

    def write_marker(self, path):
        with SQLiteNoFollow(path) as db:
            self.assertEqual(db.status, 0)
            db.exec("PRAGMA journal_mode=DELETE; CREATE TABLE marker(x INTEGER); INSERT INTO marker VALUES(42);")

    def assert_original_empty(self):
        self.assertEqual(os.fstat(self.db_fd).st_size, 0)
        self.assertEqual(os.pread(self.db_fd, 1, 0), b"")

    def test_ordinary_file_substituted_after_preflight(self):
        self.db_path.rename(self.root / "held-fixture")
        self.create_empty(self.db_path)
        self.assertFalse(snapshot(self.root, self.root_fd, self.db_fd))
        # Deliberately invoke the unsafe path reopen ONLY in this fixture.
        self.write_marker(self.db_path)
        self.assert_original_empty()
        self.assertNotEqual(
            identity(os.fstat(self.db_fd)), identity(self.db_path.stat())
        )
        self.assertGreater(self.db_path.stat().st_size, 0)

    def test_ordinary_directory_substituted_after_preflight(self):
        self.root.rename(self.parent / "held-app")
        self.root.mkdir(mode=0o700)
        self.create_empty(self.db_path)
        self.assertFalse(snapshot(self.root, self.root_fd, self.db_fd))
        self.write_marker(self.db_path)
        self.assert_original_empty()
        self.assertNotEqual(
            identity(os.fstat(self.root_fd)), identity(self.root.stat())
        )
        self.assertGreater(self.db_path.stat().st_size, 0)

    def test_relative_handle_operation_stays_in_held_root(self):
        held_root = self.parent / "held-app"
        self.root.rename(held_root)
        self.root.mkdir(mode=0o700)
        self.assertFalse(snapshot(self.root, self.root_fd, self.db_fd))
        # Underlying primitive only: no SQLite or VFS claim. In a real
        # operation, this root identity drift must cause refusal, not write.
        fd = os.open(
            "capability-probe", os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW,
            0o600, dir_fd=self.root_fd,
        )
        try:
            self.assertEqual(os.write(fd, b"synthetic-probe"), len(b"synthetic-probe"))
            os.fsync(fd)
        finally:
            os.close(fd)
        self.assertFalse((self.root / "capability-probe").exists())
        self.assertEqual((held_root / "capability-probe").read_bytes(), b"synthetic-probe")
        self.assert_original_empty()

    def test_hardlink_added_after_preflight_is_not_rejected_by_nofollow(self):
        alias = self.root / "alias-fixture"
        os.link(self.db_path, alias)
        self.assertEqual(os.fstat(self.db_fd).st_nlink, 2)
        self.assertFalse(snapshot(self.root, self.root_fd, self.db_fd))
        # NOFOLLOW is not an nlink check. Both names are private synthetic data.
        self.write_marker(self.db_path)
        self.assertEqual(identity(alias.stat()), identity(self.db_path.stat()))
        self.assertGreater(alias.stat().st_size, 0)

    def test_final_symlink_refused_by_real_nofollow(self):
        target = self.root / "target-fixture"
        self.create_empty(target)
        self.db_path.rename(self.root / "held-fixture")
        self.db_path.symlink_to(target)
        self.assertFalse(snapshot(self.root, self.root_fd, self.db_fd))
        with SQLiteNoFollow(self.db_path) as db:
            self.assertNotEqual(db.status, 0)
        self.assertEqual(target.stat().st_size, 0)
        self.assert_original_empty()

    def test_each_late_sidecar_refused_by_snapshot_without_open(self):
        target = self.root / "sentinel-fixture"
        target.write_bytes(b"fixture-sentinel")
        for suffix in SIDECARS:
            path = self.root / (NAME + suffix)
            for create in (
                lambda p: self.create_empty(p),
                lambda p: p.symlink_to(target),
                lambda p: os.link(target, p),
            ):
                self.assertTrue(snapshot(self.root, self.root_fd, self.db_fd))
                create(path)
                self.assertFalse(snapshot(self.root, self.root_fd, self.db_fd))
                # Never invoke SQLite with the planted sidecar. No claim
                # that a snapshot prevents a concurrent replacement.
                path.unlink()
                self.assertEqual(target.read_bytes(), b"fixture-sentinel")
        self.assert_original_empty()

    def test_real_rollback_journal_is_a_separate_file(self):
        with SQLiteNoFollow(self.db_path) as db:
            self.assertEqual(db.status, 0)
            db.exec("PRAGMA journal_mode=DELETE; PRAGMA synchronous=FULL; CREATE TABLE marker(x INTEGER); INSERT INTO marker VALUES(1);")
            db.exec("BEGIN IMMEDIATE; INSERT INTO marker VALUES(2);")
            journal = self.root / (NAME + "-journal")
            meta = journal.lstat()
            self.assertTrue(stat.S_ISREG(meta.st_mode))
            self.assertEqual(meta.st_nlink, 1)
            self.assertNotEqual(identity(meta), identity(os.fstat(self.db_fd)))
            self.assertFalse(snapshot(self.root, self.root_fd, self.db_fd))
            db.exec("ROLLBACK;")
            self.assertFalse(journal.exists())
        with closing(sqlite3.connect(self.db_path.as_uri() + "?mode=ro", uri=True)) as db:
            self.assertEqual(db.execute("SELECT x FROM marker ORDER BY x").fetchall(), [(1,)])
        self.assertTrue(snapshot(self.root, self.root_fd, self.db_fd))


if __name__ == "__main__":
    if sys.platform.startswith("linux"):
        library = ctypes.CDLL(ctypes.util.find_library("sqlite3"))
        library.sqlite3_libversion.restype = ctypes.c_char_p
        print("Diagnostic SQLite C système", library.sqlite3_libversion().decode("ascii"),
              "| Python SQLite", sqlite3.sqlite_version, flush=True)
    unittest.main(verbosity=2)
