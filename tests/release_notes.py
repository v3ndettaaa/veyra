"""Check the changelog format and the contract with the Linux packaging job."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
from release_notes import render, section


class ReleaseNotesTests(unittest.TestCase):
    def setUp(self):
        self.changes = """## Unreleased
Draft item

## v2.0.0
### Fonts
![Preview](docs/images/fonts.png)

## v1.6.0
Older item
"""

    def test_scopes_and_links(self):
        body = render("v2.0.0", "2.0.0", self.changes, "v1.6.0")
        self.assertIn("### Fonts", body)
        self.assertNotIn("Older item", body)
        self.assertNotIn("Draft item", body)
        self.assertIn("/v2.0.0/docs/images/fonts.png", body)
        self.assertIn("/compare/v1.6.0...v2.0.0", body)
        self.assertEqual(section(self.changes, "Unreleased"), "Draft item")
        for filename in (
            "Veyra-v2.0.0-x86_64.AppImage",
            "Veyra-v2.0.0-x86_64.AppImage.zsync",
            "veyra-v2.0.0-x86_64-linux.tar.gz",
            "SHA256SUMS.txt",
        ):
            self.assertIn(f"/download/v2.0.0/{filename})", body)

    def test_rejects_mismatched_or_missing_notes(self):
        for version, changes in [
            ("1.6.0", self.changes),
            ("2.0.0", "## v2.0.0\n"),
            ("2.0.0", "## Unreleased"),
            ("2.0.0", self.changes * 2),
        ]:
            with self.assertRaises(ValueError):
                render("v2.0.0", version, changes, "v1.6.0")


if __name__ == "__main__":
    unittest.main()
