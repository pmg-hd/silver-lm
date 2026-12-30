"""The gate checks evidence, never visual quality. All pictures here are fixtures."""
from copy import deepcopy
from pathlib import Path
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

import review
import gallery
from html.parser import HTMLParser
from urllib.parse import unquote


class ReviewTests(unittest.TestCase):
    def setUp(self):
        self.people = review.approved()
        self.name, self.spec = next(iter(self.people.items()))
        self.images = {"game/frame_00030.png": "a", "game/frame_00060.png": "b"}
        self.reports = {role: {
            "by": role, "who": self.name, "row": self.spec["variant"], "capture": "seal",
            "views": {k: f"{role} observation {k}" for k in review.VIEWS},
            "landmarks": {k: f"{role} landmark {k}" for k in self.spec["landmarks"]},
            "scene": dict(zip(("meeting", "dialogue"), self.images)),
            "scores": {k: dict(value=5, view="front", why=f"{role} reason for {k}")
                       for k in review.AXES},
            "comparison": {k: {
                "target": f"Selected target for {k}", "parity": True,
                "observed": {v: f"{role} compared {k} at {v}" for v in views},
            } for k, views in review.PROOFS.items()},
            "defects": [], "verdict": "pass",
        } for role in review.ROLES}

    def audit(self, reports):
        review.audit(self.name, self.spec, reports, "seal", self.images)

    def test_worst_score_wins(self):
        self.audit(self.reports)
        for axis in review.AXES:
            score = 4 if axis in review.CRITICAL else 3
            draft = deepcopy(self.reports)
            draft["reviewer"]["scores"][axis]["value"] = score
            with self.assertRaises(ValueError):
                self.audit(draft)

    def test_one_bad_angle_or_rubber_stamp_blocks_a_perfect_score(self):
        for feature, views in review.PROOFS.items():
            draft = deepcopy(self.reports)
            proof = draft["reviewer"]["comparison"][feature]
            proof["parity"] = False
            with self.assertRaisesRegex(ValueError, feature):
                self.audit(draft)
            proof["parity"] = True
            del proof["observed"][views[-1]]
            with self.assertRaisesRegex(ValueError, feature):
                self.audit(draft)
        copy = deepcopy(self.reports)
        copy["reviewer"]["views"] = copy["artist"]["views"]
        with self.assertRaisesRegex(ValueError, "duplicated"):
            self.audit(copy)

    def test_secondary_sources(self):
        self.assertIn(review.REFERENCES / "author-paintover.png", review.secondary())
        with patch.object(review, "approved", return_value=self.people), patch.object(
                review, "digest", return_value="bad"):
            with self.assertRaisesRegex(ValueError, "Reference changed"):
                review.secondary()

    def test_unreviewed_or_wrong_evidence(self):
        for change in [dict(row="X"), dict(by="ARTIST"), dict(views={}), dict(landmarks={}),
                       dict(capture="old"), dict(defects=["clipping"]), dict(verdict="unreviewed"),
                       dict(scene=dict(meeting="game/frame_00030.png", dialogue="unseen.png"))]:
            draft = deepcopy(self.reports)
            draft["reviewer"].update(change)
            with self.assertRaises(ValueError):
                self.audit(draft)

    def test_gallery_keeps_defects_visible_and_escaped(self):
        with TemporaryDirectory() as tmp:
            root = Path(tmp)
            self.assertEqual(gallery.findings(root, self.name), "")
            report = root / f"{self.name}-artist.json"
            review.write(report, {"who": self.name, "defects": ["Broken <hem>"]})
            html = gallery.findings(root, self.name)
            self.assertIn("Requiere correcciones", html)
            self.assertIn("Broken &lt;hem&gt;", html)

    def test_blank_capture_and_changed_frame_block(self):
        with TemporaryDirectory() as tmp, patch.object(review, "run"), patch.object(
                review, "fingerprint", return_value="fixture"):
            folder = Path(tmp) / "trial"

            def fake_render(*args):
                if "lineup" in str(args[0]):
                    view = Path(args[1])
                    view.mkdir()
                    (view / ("motion_00.png" if "--motion" in args else "lineup_00.png")).write_bytes(b"x")
                if "--headless" in args:
                    (folder / "game").mkdir()
                    for t in range(95):
                        (folder / "game" / f"frame_{30*t:05d}.png").write_bytes(b"x")

            review.run.side_effect = fake_render
            review.capture(folder)
            gallery.generate(folder)
            class Links(HTMLParser):
                def handle_starttag(inner, tag, attrs):
                    for key, link in attrs:
                        if key in ("src", "href"):
                            self.assertTrue((folder / unquote(link)).is_file(), link)
            Links().feed((folder / "index.html").read_text(encoding="utf8"))
            with self.assertRaisesRegex(ValueError, "has not reviewed"):
                review.verify(folder, self.name)
            (folder / "game/frame_00000.png").write_bytes(b"changed")
            with self.assertRaisesRegex(ValueError, "Stale"):
                review.verify(folder, self.name)
            with self.assertRaises(FileExistsError):
                review.capture(folder)


if __name__ == "__main__":
    unittest.main()
