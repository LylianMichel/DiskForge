"""Validate the synthetic fixture contract only; no DiskForge/OS integration."""
import json
from pathlib import Path
import unittest

ROOT = Path(__file__).parent
FILES = ("filesystem.json", "transfers.json", "sqlite.json", "launchers.json")


class Fixtures(unittest.TestCase):
    def test_contract(self):
        for file in FILES:
            data = json.loads((ROOT / file).read_text(encoding="utf-8"))
            self.assertEqual(data["schema_version"], 1)
            self.assertIs(data["synthetic"], True)
            self.assertTrue(data["cases"])
            ids = set()
            for item in data["cases"]:
                with self.subTest(file=file, case=item["id"]):
                    self.assertNotIn(item["id"], ids)
                    ids.add(item["id"])
                    self.assertIn("operation", item)
                    self.assertIsInstance(item["input"], dict)
                    expected = item["expected"]
                    self.assertIn("status", expected)
                    if file == "transfers.json":
                        self.assertIs(expected["source_preserved"], True)
                        self.assertIs(expected["destination_overwritten"], False)
                        self.assertIs(expected["automatic_delete"], False)
                        self.assertEqual(expected["destination_verified"],
                                         expected["status"] == "verified")
                    elif file == "filesystem.json":
                        self.assertEqual(expected["writes"], 0)
                    elif file == "launchers.json":
                        self.assertIs(expected["automatic_move"], False)
                        self.assertIs(expected["credential_access"], False)
                    elif file == "sqlite.json":
                        self.assertIs(expected["source_preserved"], True)
                        self.assertIs(expected["success_recorded"], False)


if __name__ == "__main__":
    unittest.main(verbosity=2)
