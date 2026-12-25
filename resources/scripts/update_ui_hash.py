#!/usr/bin/env python3

import hashlib
import gzip
import re
from pathlib import Path


def main() -> None:
    templates = Path(__file__).resolve().parents[1] / "html-templates"
    asset = templates / "ui.js.min.gz"
    digest = hashlib.sha256(asset.read_bytes()).hexdigest()[:12]
    (templates / "ui.hash").write_text(digest)
    for path in templates.glob("*.min.gz"):
        if path == asset:
            continue
        raw = gzip.decompress(path.read_bytes()).decode()
        updated = re.sub(r"ui-[0-9a-f]{12}", f"ui-{digest}", raw)
        if updated != raw:
            path.write_bytes(gzip.compress(updated.encode(), compresslevel=9, mtime=0))
    print(f"Updated ui.hash to {digest}")


if __name__ == "__main__":
    main()
