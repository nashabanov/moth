"""Offline release checks. No registry access or package permissions."""
import gzip
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

SCRIPT = Path(__file__).resolve().parents[2] / "scripts/bottles.py"
SHA = "a" * 40


class Bottles(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        (self.root / "tap.patch").write_text("formula changes")
        for name in ("moth", "moth-menu"):
            filename = f"{name}--0.1.1.arm64_tahoe.bottle.tar.gz"
            blob = gzip.compress(name.encode())
            (self.root / filename).write_bytes(blob)
            tag = dict(local_filename=filename, sha256=hashlib.sha256(blob).hexdigest(),
                       tab={"arch": "arm64", "source": {"scm_revision": SHA}, "built_on": {"os": "Macintosh"}},
                       installed_size=100)
            data = dict(formula=dict(name=name, pkg_version="0.1.1", desc=f"Description of {name}",
                                     license="MIT", tap_git_revision=SHA),
                        bottle=dict(root_url="https://ghcr.io/v2/nashabanov/moth", rebuild=0,
                                    cellar="/opt/homebrew/Cellar", tags={"arm64_tahoe": tag}))
            (self.root / filename.replace("tar.gz", "json")).write_text(
                json.dumps({f"nashabanov/moth/{name}": data}))

    def test_candidate_tap_cannot_reuse_published_bottles(self):
        tap = self.root / "tap"
        (tap / "Formula").mkdir(parents=True)
        for name in ("moth", "moth-menu"):
            recipe = (SCRIPT.parents[1] / "Formula" / f"{name}.rb").read_text()
            self.assertIn("  bottle do", recipe)
            (tap / "Formula" / f"{name}.rb").write_text(recipe)
        subprocess.run(["git", "init", "-q", str(tap)], check=True)
        subprocess.run(["git", "-C", str(tap), "-c", "user.name=Test", "-c",
                        "user.email=test@example.invalid", "commit", "-qm", "test", "--allow-empty"], check=True)
        sha = subprocess.check_output(["git", "-C", str(tap), "rev-parse", "HEAD"], text=True).strip()
        brew = self.root / "brew"
        brew.write_text('#!/bin/sh\necho "$TEST_TAP"\n')
        brew.chmod(0o755)
        env = dict(os.environ, GITHUB_ACTIONS="true", GITHUB_SHA=sha, TEST_TAP=str(tap),
                   PATH=f"{self.root}:{os.environ['PATH']}")
        subprocess.run(["bash", str(SCRIPT.with_name("stage-formulas.sh")), "0.1.1"], env=env, check=True)
        for recipe in (tap / "Formula").glob("*.rb"):
            self.assertIn(sha, recipe.read_text())
            self.assertNotIn("  bottle do", recipe.read_text())

    def stage(self, digest=None, source=SHA):
        cmd = [sys.executable, str(SCRIPT), str(self.root), source, "0.1.1", "123"]
        if digest is not None:
            cmd.append(digest)
        return subprocess.run(cmd, capture_output=True, text=True)

    def test_exact_pair(self):
        result = self.stage()
        self.assertEqual(result.returncode, 0, result.stderr)
        digest = result.stdout.strip()
        self.assertEqual(self.stage(digest).returncode, 0)
        data = json.loads((self.root / "review.json").read_text())
        self.assertEqual(set(data["packages"]), {"moth", "moth-menu"})
        for name, entry in data["packages"].items():
            blobs = self.root / name / "blobs/sha256"
            index = json.loads((blobs / entry["index"]).read_text())
            self.assertEqual(index["annotations"]["org.opencontainers.image.source"],
                             "https://github.com/nashabanov/moth")
            notes = index["manifests"][0]["annotations"]
            self.assertEqual(notes["sh.brew.bottle.digest"], entry["sha256"])
            self.assertEqual(notes["org.opencontainers.image.ref.name"], "0.1.1.arm64_tahoe")
        for bad in ("", "b" * 64):
            self.assertNotEqual(self.stage(bad).returncode, 0)
        self.assertNotEqual(self.stage(digest, "b" * 40).returncode, 0)
        next(self.root.glob("*.tar.gz")).write_bytes(b"changed")
        self.assertNotEqual(self.stage(digest).returncode, 0)

    def test_registry_preflight_and_partial_failure(self):
        digest = self.stage().stdout.strip()
        tool = self.root / "skopeo"
        tool.write_text("""#!/bin/bash
echo "$*" >> calls
if [[ $1 == inspect ]]; then
    if [[ $3 == *moth-menu:* && $MODE == exists ]]; then exit 0; fi
    if [[ $MODE == denied ]]; then echo denied >&2; exit 1; fi
    if [[ -f pushed && $3 != *moth-menu:* ]]; then
        cat moth/blobs/sha256/$(jq -r .packages.moth.index review.json)
        exit 0
    fi
    echo 'manifest unknown' >&2
    exit 1
fi
if [[ $1 == copy && $* != *moth-menu:* ]]; then touch pushed; exit 0; fi
exit 2
""")
        tool.chmod(0o700)
        for mode, copies in [("exists", 0), ("denied", 0), ("partial", 2)]:
            calls = self.root / "calls"
            calls.write_text("")
            result = subprocess.run(["bash", SCRIPT.with_name("publish-bottles.sh"), "."],
                cwd=self.root, capture_output=True,
                env=dict(os.environ, PATH=str(self.root) + ":" + os.environ["PATH"],
                         APPROVED=digest, MODE=mode))
            self.assertNotEqual(result.returncode, 0)
            self.assertEqual(calls.read_text().count("copy "), copies)

    def test_wrong_checkout_and_modified_tap(self):
        digest = self.stage().stdout.strip()
        (self.root / "tap.patch").write_text("different formula changes")
        self.assertNotEqual(self.stage(digest).returncode, 0)
        p = next(self.root.glob("*.bottle.json"))
        data = json.loads(p.read_bytes())
        tab = next(iter(data.values()))["bottle"]["tags"]["arm64_tahoe"]["tab"]
        tab["source"]["scm_revision"] = "b" * 40
        p.write_text(json.dumps(data))
        self.assertNotEqual(self.stage().returncode, 0)

    def test_incomplete_pair(self):
        next(self.root.glob("*.json")).unlink()
        self.assertNotEqual(self.stage().returncode, 0)

    def test_foreign_target(self):
        p = next(self.root.glob("*.json"))
        p.write_text(p.read_text().replace("arm64_tahoe", "x86_64"))
        self.assertNotEqual(self.stage().returncode, 0)


if __name__ == "__main__":
    unittest.main()
