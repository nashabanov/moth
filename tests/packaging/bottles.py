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
TAP_SHA = "b" * 40
XRAY = "233f0c66681cd0726f81a6b2b6ed6a5710869e312047b522e46ed53035bebd26"


class Bottles(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        (self.root / "tap.patch").write_text("formula changes")
        (self.root / "tap-revision").write_text(TAP_SHA + "\n")
        recipes = self.root / "Formula"
        recipes.mkdir()
        (recipes / "moth-xray.rb").write_text(
            '  url "https://github.com/XTLS/Xray-core/releases/download/v26.11.9/Xray-macos-arm64-v8a.zip"\n'
            f'  sha256 "{XRAY}"\n')
        for name in ("moth", "moth-menu"):
            (recipes / f"{name}.rb").write_text(
                f'  url "https://github.com/nashabanov/moth.git", revision: "{SHA}"\n'
                '  version "0.1.1"\n\n  bottle do\n  end\n\n  depends_on "nashabanov/tap/moth-xray"\n')
            filename = f"{name}--0.1.1.arm64_tahoe.bottle.tar.gz"
            blob = gzip.compress(name.encode())
            (self.root / filename).write_bytes(blob)
            tag = dict(local_filename=filename, sha256=hashlib.sha256(blob).hexdigest(),
                       tab={"arch": "arm64", "source": {"scm_revision": SHA}, "built_on": {"os": "Macintosh"},
                            "runtime_dependencies": [dict(full_name="nashabanov/tap/moth-xray",
                                                          version="26.11.9", declared_directly=True)]},
                       installed_size=100)
            data = dict(formula=dict(name=name, pkg_version="0.1.1", desc=f"Description of {name}",
                                     license="MIT", tap_git_revision=TAP_SHA),
                        bottle=dict(root_url="https://ghcr.io/v2/nashabanov/moth", rebuild=0,
                                    cellar="/opt/homebrew/Cellar", tags={"arm64_tahoe": tag}))
            (self.root / filename.replace("tar.gz", "json")).write_text(
                json.dumps({f"nashabanov/tap/{name}": data}))

    def test_candidate_tap_cannot_reuse_published_bottles(self):
        tap = self.root / "tap"
        (tap / "Formula").mkdir(parents=True)
        for recipe in (self.root / "Formula").glob("*.rb"):
            (tap / "Formula" / recipe.name).write_text(recipe.read_text())
        subprocess.run(["git", "init", "-q", str(tap)], check=True)
        subprocess.run(["git", "-C", str(tap), "add", "Formula"], check=True)
        subprocess.run(["git", "-C", str(tap), "remote", "add", "origin",
                        "https://github.com/nashabanov/homebrew-tap"], check=True)
        subprocess.run(["git", "-C", str(tap), "-c", "user.name=Test", "-c",
                        "user.email=test@example.invalid", "commit", "-qm", "test", "--allow-empty"], check=True)
        sha = "c" * 40
        brew = self.root / "brew"
        brew.write_text('#!/bin/sh\ntest "$*" = "--repository nashabanov/tap" && echo "$TEST_TAP"\n')
        brew.chmod(0o755)
        env = dict(os.environ, GITHUB_ACTIONS="true", GITHUB_SHA=sha, TEST_TAP=str(tap),
                   PATH=f"{self.root}:{os.environ['PATH']}")
        subprocess.run(["bash", str(SCRIPT.with_name("stage-formulas.sh")), "0.1.1"], env=env, check=True)
        for name in ("moth", "moth-menu"):
            recipe = tap / "Formula" / f"{name}.rb"
            self.assertIn(sha, recipe.read_text())
            self.assertNotIn("  bottle do", recipe.read_text())
            self.assertIn('  version "0.1.1"\n\n  depends_on "nashabanov/tap/moth-xray"', recipe.read_text())
        self.assertIn(XRAY, (tap / "Formula/moth-xray.rb").read_text())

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
        self.assertEqual(data["tap_revision"], TAP_SHA)
        self.assertEqual(set(data["formulae"]), {"moth", "moth-menu", "moth-xray"})
        self.assertEqual(data["xray"], {"version": "26.11.9", "sha256": XRAY})
        descriptors = json.loads((self.root / "moth/index.json").read_bytes())["manifests"]
        record = descriptors[1]
        self.assertEqual(record["annotations"]["org.opencontainers.image.ref.name"], "homebrew-0.1.1")
        marker = self.root / "moth/blobs/sha256" / record["digest"].removeprefix("sha256:")
        notes = json.loads(marker.read_bytes())["annotations"]
        self.assertEqual(json.loads(notes["io.github.nashabanov.moth.review"]), data)
        self.assertEqual(notes["io.github.nashabanov.moth.approved"], digest)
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

    def test_require_the_reviewed_tap_and_engine(self):
        digest = self.stage().stdout.strip()
        recipe = self.root / "Formula/moth.rb"
        recipe.write_text(recipe.read_text() + "# drift\n")
        self.assertNotEqual(self.stage(digest).returncode, 0)
        path = next(self.root.glob("*.bottle.json"))
        raw = path.read_text()
        for old, new in ((TAP_SHA, SHA), ("nashabanov/tap/moth-xray", "nashabanov/moth/moth-xray"),
                         ("26.11.9", "26.12.1")):
            path.write_text(raw.replace(old, new))
            self.assertNotEqual(self.stage().returncode, 0)
        path.write_text(raw)
        (self.root / "Formula/moth-xray.rb").write_text('  version "26.12.1"\n')
        self.assertNotEqual(self.stage().returncode, 0)

    def test_registry_preflight_and_partial_failure(self):
        digest = self.stage().stdout.strip()
        self.assertEqual(self.stage(digest).returncode, 0)
        tool = self.root / "skopeo"
        tool.write_text("""#!/bin/bash
echo "$*" >> calls
if [[ $1 == inspect ]]; then
    if [[ $3 == *moth-menu:* && $MODE == exists ]]; then exit 0; fi
    if [[ $3 == *:homebrew-* && $MODE == published ]]; then exit 0; fi
    if [[ $MODE == denied ]]; then echo denied >&2; exit 1; fi
    if [[ -f ${3##*/} ]]; then cat "${3##*/}"; exit 0; fi
    echo 'manifest unknown' >&2
    exit 1
fi
[[ $1 == copy && $2 == --all && $3 == --preserve-digests ]] || exit 2
[[ $MODE != partial || $5 != *moth-menu:* ]] || exit 2
key=${5##*/}
name=${key%:*}
digest=$(jq -er --arg ref "${key##*:}" '
    .manifests[] | select(.annotations["org.opencontainers.image.ref.name"] == $ref) | .digest' "$name/index.json")
cat "$name/blobs/sha256/${digest#sha256:}" > "$key"
""")
        tool.chmod(0o700)
        for mode, copies in [("exists", 0), ("denied", 0), ("published", 0), ("partial", 2), ("ok", 3)]:
            for path in self.root.glob("moth*:*"):
                path.unlink()
            calls = self.root / "calls"
            calls.write_text("")
            result = subprocess.run(["bash", SCRIPT.with_name("publish-bottles.sh"), "."],
                cwd=self.root, capture_output=True,
                env=dict(os.environ, PATH=str(self.root) + ":" + os.environ["PATH"],
                         APPROVED=digest, MODE=mode))
            self.assertEqual(result.returncode == 0, mode == "ok", result.stderr)
            uploads = [s for s in calls.read_text().splitlines() if s.startswith("copy ")]
            self.assertEqual(len(uploads), copies, mode)
            if uploads:
                self.assertIn("/moth:0.1.1", uploads[0])
                self.assertIn("/moth-menu:0.1.1", uploads[1])
            if mode == "ok":
                self.assertTrue(uploads[-1].endswith("/moth:homebrew-0.1.1"))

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
