"""Check repository and offline Markdown targets, including case and heading anchors."""
from pathlib import Path
import re
import sys
from urllib.parse import unquote

root = Path(sys.argv[1] if len(sys.argv) > 1 else ".").resolve()
errors = []
for page in [*root.glob("*.md"), *(root / "docs").glob("*.md")]:
    content = re.sub(r"```.*?```", "", page.read_text(), flags=re.S)
    for link in re.findall(r'(?:\]\(|<img [^>]*src=")([^ ")]+)', content):
        if "://" in link or link.startswith("mailto:"):
            continue
        name, _, anchor = unquote(link).partition("#")
        target = page.parent / name if name else page
        if not target.exists() or any(
            p.name not in (entry.name for entry in p.parent.iterdir())
            for p in (target, *target.parents) if p.name not in ("", "..") and root in p.parents
        ):
            errors.append((page, link))
        elif anchor and target.suffix == ".md":
            headings = re.findall(r"^#+ (.+)$", target.read_text(), re.M)
            if anchor not in {re.sub(r"[^\w -]", "", h.lower()).replace(" ", "-") for h in headings}:
                errors.append((page, link))
for page, link in errors:
    print(f"{page.relative_to(root)}: broken link to {link}")
sys.exit(bool(errors))
