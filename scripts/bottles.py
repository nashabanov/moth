"""Generate reproducible Homebrew OCI layouts from bottle JSON, without credentials.

Homebrew's uploader assumes a homebrew-* repository for third-party taps.
Use the actual repository and bind both bottle layers to one approval digest.
"""
import gzip
import hashlib
import json
from pathlib import Path
import re
import sys

REPO = "nashabanov/moth"
TAP = "nashabanov/tap"
XRAY = json.loads(Path(__file__).with_name("macos-xray.json").read_bytes())
SOURCE = f"https://github.com/{REPO}"
ROOT = f"https://ghcr.io/v2/{REPO}"
TARGET = "arm64_tahoe"
OCI = "application/vnd.oci.image."


def require(condition, message):
    if not condition:
        raise SystemExit(message)


def encode(value):
    return json.dumps(value, sort_keys=True, separators=(",", ":")).encode()


def sha(data):
    return hashlib.sha256(data).hexdigest()


def layout(root, name, revision, version, tap_revision):
    prefix = f"{name}--{version}.{TARGET}.bottle"
    metadata = (root / f"{prefix}.json").read_bytes()
    item = json.loads(metadata)[f"{TAP}/{name}"]
    formula, bottle = item["formula"], item["bottle"]
    require(formula["name"] == name and formula["pkg_version"] == version
            and formula["license"] == "MIT" and formula["desc"].strip()
            and formula["tap_git_revision"] == tap_revision, "Unexpected formula metadata")
    require(bottle["root_url"] == ROOT and list(bottle["tags"]) == [TARGET],
            "Unexpected registry or bottle target")
    tag = bottle["tags"][TARGET]
    rebuild = bottle["rebuild"]
    require(type(rebuild) is int and rebuild >= 0, "Invalid rebuild")
    ref = version + (f"-{rebuild}" if rebuild else "")
    filename = prefix + (f".{rebuild}" if rebuild else "") + ".tar.gz"
    require(tag["local_filename"] == filename, "Unexpected bottle filename")
    data = (root / filename).read_bytes()
    require(sha(data) == tag["sha256"], "Bottle checksum mismatch")
    tab = tag["tab"]
    require(tab["arch"] == "arm64", "Expected an arm64 receipt")
    require(tab.get("source", {}).get("scm_revision") == revision, "Incorrect source checkout")
    deps = tab.get("runtime_dependencies", [])
    require(len(deps) == 1 and deps[0]["full_name"] == f"{TAP}/moth-xray"
            and deps[0]["version"] == XRAY["version"] and deps[0]["declared_directly"] is True,
            "Expected the qualified Xray dependency")
    out = root / name
    blobs = out / "blobs/sha256"
    blobs.mkdir(parents=True, exist_ok=True)

    def store(kind, raw):
        digest = sha(raw)
        (blobs / digest).write_bytes(raw)
        return dict(mediaType=OCI + kind, digest="sha256:" + digest, size=len(raw))

    platform = dict(os="darwin", architecture="arm64")
    with gzip.open(root / filename) as stream:
        uncompressed = hashlib.sha256()
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            uncompressed.update(block)
    config = store("config.v1+json", encode(dict(
        **platform, rootfs=dict(type="layers", diff_ids=["sha256:" + uncompressed.hexdigest()]))))
    layer = store("layer.v1.tar+gzip", data)
    layer["annotations"] = {"org.opencontainers.image.title": filename}
    labels = {"title": name, "description": formula["desc"], "version": version,
              "revision": revision, "source": SOURCE, "url": SOURCE, "licenses": "MIT",
              "ref.name": ref}
    labels = {"org.opencontainers.image." + k: v for k, v in labels.items()}
    brew = {
        "org.opencontainers.image.ref.name": f"{version}.{TARGET}" + (f".{rebuild}" if rebuild else ""),
        "sh.brew.bottle.digest": tag["sha256"],
        "sh.brew.bottle.size": str(len(data)),
        "sh.brew.bottle.installed_size": str(tag["installed_size"]),
        "sh.brew.license": "MIT",
        "sh.brew.tab": encode(tab).decode(),
    }
    if tag.get("path_exec_files"):
        brew["sh.brew.path_exec_files"] = ",".join(tag["path_exec_files"])
    manifest = store("manifest.v1+json", encode(dict(
        schemaVersion=2, mediaType=OCI + "manifest.v1+json", config=config,
        layers=[layer], annotations={**labels, **brew})))
    manifest.update(platform=platform, annotations=brew)
    index = store("index.v1+json", encode(dict(
        schemaVersion=2, mediaType=OCI + "index.v1+json", manifests=[manifest], annotations=labels)))
    index["annotations"] = {"org.opencontainers.image.ref.name": ref}
    (out / "index.json").write_bytes(encode(dict(schemaVersion=2, manifests=[index])))
    (out / "oci-layout").write_bytes(encode(dict(imageLayoutVersion="1.0.0")))
    return dict(index=index["digest"].split(":")[1], sha256=tag["sha256"], ref=ref,
                metadata=sha(metadata), target=TARGET, cellar=tag.get("cellar", bottle.get("cellar")))


def add_approval(root, review, approved, version):
    """Reuse the CLI layers under a final, separately published review tag."""
    layout_path = root / "moth/index.json"
    layout = json.loads(layout_path.read_bytes())
    descriptor = layout["manifests"][0].copy()
    blobs = root / "moth/blobs/sha256"
    marker = json.loads((blobs / descriptor["digest"].removeprefix("sha256:")).read_bytes())
    ref = f"homebrew-{version}"
    marker["annotations"].update({
        "org.opencontainers.image.ref.name": ref,
        "io.github.nashabanov.moth.review": review.decode(),
        "io.github.nashabanov.moth.approved": approved,
    })
    data = encode(marker)
    (blobs / sha(data)).write_bytes(data)
    descriptor.update(digest="sha256:" + sha(data), size=len(data),
                      annotations={"org.opencontainers.image.ref.name": ref})
    layout["manifests"].append(descriptor)
    layout_path.write_bytes(encode(layout))


def main(root, revision, version, run, approved=None):
    require(re.fullmatch("[a-f0-9]{40}", revision) and re.fullmatch(r"\d+\.\d+\.\d+", version)
            and run.isdecimal(), "Invalid source, version or run")
    tap_revision = (root / "tap-revision").read_text().strip()
    require(re.fullmatch("[a-f0-9]{40}", tap_revision), "Invalid tap revision")
    packages = {name: layout(root, name, revision, version, tap_revision) for name in ("moth", "moth-menu")}
    recipes = {name: (root / "Formula" / f"{name}.rb").read_bytes() for name in (*packages, "moth-xray")}
    engine = recipes["moth-xray"].decode().splitlines()
    url = f'https://github.com/XTLS/Xray-core/releases/download/v{XRAY["version"]}/Xray-macos-arm64-v8a.zip'
    require(f'  url "{url}"' in engine and f'  sha256 "{XRAY["sha256"]}"' in engine, "Unexpected Xray pin")
    review = encode(dict(source=revision, version=version, run=run, packages=packages, xray=XRAY,
                         tap_revision=tap_revision, formulae={k: sha(v) for k, v in recipes.items()},
                         tap_patch=sha((root / "tap.patch").read_bytes())))
    if approved is not None:
        require(sha(review) == approved, "Review digest mismatch")
        add_approval(root, review, approved, version)
    (root / "review.json").write_bytes(review)
    print(sha(review))


if __name__ == "__main__":
    main(Path(sys.argv[1]), *sys.argv[2:])
