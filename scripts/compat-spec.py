#!/usr/bin/env python3
"""Writes the endpoint list of a Git host's published API spec, for Forge's compatibility
coverage (D147): one `METHOD /path` line per operation, sorted, under a header naming the
source and its SHA-256. Only the methods and paths are kept: they are the interface, not the
upstream text.

    python3 -I scripts/compat-spec.py <name> <version> <url> > crates/halite-forge/compat/<name>-<version>.txt

e.g. gitea 28.4.0 https://raw.githubusercontent.com/go-gitea/gitea/v28.4.0/templates/swagger/v1-openapi3.generated.json
"""

import hashlib
import json
import sys
import urllib.request

METHODS = ("get", "put", "post", "delete", "patch", "head", "options")


def main() -> None:
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    name, version, url = sys.argv[1:]
    with urllib.request.urlopen(url) as response:
        raw = response.read()
    spec = json.loads(raw)
    lines = sorted(
        f"{method.upper()} {path}"
        for path, item in spec["paths"].items()
        for method in item
        if method in METHODS
    )
    print(f"# {name} {version} API: the operations of its published spec, methods and paths only.")
    print(f"# Source: {url}")
    print(f"# SHA-256 of the source: {hashlib.sha256(raw).hexdigest()}")
    print("# Written by scripts/compat-spec.py; don't edit by hand.")
    for line in lines:
        print(line)


if __name__ == "__main__":
    main()
