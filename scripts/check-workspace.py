"""Validate direct production edges, including optional and target-specific ones."""

import json
import subprocess
import sys

ALLOWED = {
    "moth-core": set(),
    "moth-user-paths": set(),
    "moth-xray": {"moth-core"},
    "moth-profiles": {"moth-core", "moth-xray", "moth-user-paths"},
    "moth-transport": {"moth-core", "moth-user-paths"},
    "moth-daemon": {"moth-core", "moth-transport", "moth-xray"},
    "moth-tui": {"moth-core", "moth-profiles", "moth-transport"},
}
ALLOWED["moth"] = set(ALLOWED)
# The privileged helper is a separate executable reached through IPC.
ALLOWED["moth-tunnel-helper"] = set()
CORE_DEPENDENCIES = {"serde", "tokio", "url", "uuid"}


def check(metadata):
    packages = {package["name"]: package for package in metadata["packages"]}
    if packages.keys() != ALLOWED.keys():
        yield "Update the workspace dependency policy for added or removed members."
        return
    for name, package in packages.items():
        if package["publish"] != []:
            yield f"{name} must inherit publish = false."
        for field in ("version", "license", "repository", "authors"):
            if not package[field] or package[field] != packages["moth"][field]:
                yield f"{name} must share the workspace {field}."
        if not package["description"]:
            yield f"{name} needs a package description."
        for dep in package["dependencies"]:
            if dep["kind"] == "dev":
                continue
            target = dep["name"]
            if target in packages and target not in ALLOWED.get(name, set()):
                yield f"Forbidden workspace dependency: {name} -> {target}"
            if name == "moth-core" and target not in CORE_DEPENDENCIES:
                yield f"Forbidden core dependency: {target}"


if __name__ == "__main__":
    metadata = subprocess.check_output(
        ["cargo", "metadata", "--no-deps", "--locked", "--format-version", "1"]
    )
    errors = list(check(json.loads(metadata)))
    if not errors:
        tree = subprocess.check_output(
            ["cargo", "tree", "--locked", "-p", "moth-core", "-e", "normal",
             "--prefix", "none", "--format", "{p}"], text=True
        )
        packages = {line.split()[0] for line in tree.splitlines()}
        for name in sorted(packages & {"reqwest", "clap", "ratatui", "crossterm"}):
            errors.append(f"Forbidden dependency in the core production tree: {name}")
    if errors:
        sys.exit("\n".join(errors))
