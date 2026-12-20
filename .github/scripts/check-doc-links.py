"""Check local inline links and Markdown heading anchors in repository docs."""

import re
from pathlib import Path
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parents[2]
LINK = re.compile(r"\]\(([^\s)]+)\)")
HEADING = re.compile(r"^ {0,3}#{1,6}\s+(.+?)\s*#*\s*$")
FENCE = re.compile(r"^ {0,3}(`{3,}|~{3,})(.*)$")


def markdown_lines(path):
    fence = ""
    for number, line in enumerate(path.read_text(encoding="utf-8").splitlines(), 1):
        marker = FENCE.match(line)
        if not fence:
            if marker:
                fence = marker[1]
            else:
                yield number, line
        elif marker and marker[1].startswith(fence) and not marker[2].strip():
            fence = ""


def heading_anchors(path):
    anchors = set()
    for _, line in markdown_lines(path):
        heading = HEADING.match(line)
        if heading:
            slug = re.sub(r"[^\w -]", "", heading[1].lower()).replace(" ", "-")
            anchor = slug
            suffix = 1
            while anchor in anchors:
                anchor = f"{slug}-{suffix}"
                suffix += 1
            anchors.add(anchor)
    return anchors


def main():
    issues = 0
    documents = sorted([*ROOT.glob("*.md"), *(ROOT / "docs").rglob("*.md")])
    anchors = {path: heading_anchors(path) for path in documents}
    for source in documents:
        for number, line in markdown_lines(source):
            for link in LINK.findall(line):
                url = urlsplit(link)
                if url.scheme or url.netloc:
                    continue
                target = (source.parent / unquote(url.path)).resolve() if url.path else source
                if not target.exists():
                    problem = "missing target"
                elif url.fragment and target.suffix.lower() == ".md":
                    if target not in anchors:
                        anchors[target] = heading_anchors(target)
                    if unquote(url.fragment) in anchors[target]:
                        continue
                    problem = "missing heading"
                else:
                    continue
                print(f"{source.relative_to(ROOT)}:{number}: {problem}: {link}")
                issues += 1
    if issues:
        return 1
    print(f"Local links and Markdown heading anchors checked in {len(documents)} documents.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
