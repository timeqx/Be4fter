"""Offline checks for retry and CI archive validation."""
import hashlib
import io
import sys
import unittest
import zipfile
from pathlib import Path
from unittest.mock import patch
from urllib.error import HTTPError

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
import publish


class Publishing(unittest.TestCase):
    def test_immutable_versions(self):
        self.assertFalse(publish.check_digest(None, "digest", "npm"))
        self.assertTrue(publish.check_digest("digest", "digest", "npm"))
        with self.assertRaisesRegex(ValueError, "different bytes"):
            publish.check_digest("other", "digest", "npm")

    def test_only_a_404_counts_as_unpublished(self):
        url = "https://example.invalid"
        for code in (403, 429, 500):
            with patch.object(publish, "request", side_effect=HTTPError(url, code, "failure", {}, None)):
                with self.assertRaises(HTTPError):
                    publish.registry(url)
        with patch.object(publish, "request", side_effect=HTTPError(url, 404, "missing", {}, None)):
            self.assertIsNone(publish.registry(url))

    def test_download_rejects_wrong_contents_and_digest(self):
        archive = io.BytesIO()
        with zipfile.ZipFile(archive, "w") as z:
            z.writestr("build.tgz", b"payload")
        data = archive.getvalue()
        item = {"id": 123, "expired": False, "digest": "sha256:" + hashlib.sha256(data).hexdigest()}
        with patch.object(publish, "request", return_value=data):
            self.assertEqual(publish.artifact(item, "build.tgz", "test"), b"payload")
            with self.assertRaisesRegex(ValueError, "Unexpected"):
                publish.artifact(item, "other.tgz", "test")
            with self.assertRaisesRegex(ValueError, "digest mismatch"):
                publish.artifact({**item, "digest": "incorrect"}, "build.tgz", "test")


if __name__ == "__main__":
    unittest.main()
