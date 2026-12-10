#!/usr/bin/env python3
"""Small static server for the web build.

Serves the pre-compressed `.wasm.br` / `.wasm.gz` files produced by
`web/build.sh`, and adds sensible cache and content-type headers.
"""

from __future__ import annotations

import argparse
import functools
import http.server
import mimetypes
import os
from pathlib import Path

mimetypes.add_type("application/wasm", ".wasm")
mimetypes.add_type("application/manifest+json", ".webmanifest")
mimetypes.add_type("image/svg+xml", ".svg")


class Handler(http.server.SimpleHTTPRequestHandler):
    def do_GET(self) -> None:  # noqa: N802
        self._serve(send_body=True)

    def do_HEAD(self) -> None:  # noqa: N802
        self._serve(send_body=False)

    def _serve(self, *, send_body: bool) -> None:
        path = Path(self.translate_path(self.path))
        if path.is_file():
            encoding, encoded = self._encoded_variant(path)
            if encoded is not None:
                ctype = mimetypes.guess_type(path.name)[0] or "application/octet-stream"
                self.send_response(200)
                self.send_header("Content-Type", ctype)
                self.send_header("Content-Length", str(encoded.stat().st_size))
                self.send_header("Content-Encoding", encoding)
                self.send_header("Vary", "Accept-Encoding")
                self.end_headers()
                if send_body:
                    with encoded.open("rb") as source:
                        self.wfile.write(source.read())
                return
        if send_body:
            super().do_GET()
        else:
            super().do_HEAD()

    def end_headers(self) -> None:
        path = self.path.split("?", 1)[0]
        if path.startswith("/pkg/"):
            self.send_header("Cache-Control", "public, max-age=31536000, immutable")
        elif path in ("/", "/index.html", "/sw.js", "/manifest.webmanifest"):
            self.send_header("Cache-Control", "no-cache")
        self.send_header("X-Content-Type-Options", "nosniff")
        super().end_headers()

    def _encoded_variant(self, path: Path) -> tuple[str, Path | None]:
        accepted = self.headers.get("Accept-Encoding", "")
        if "br" in accepted and path.with_suffix(path.suffix + ".br").is_file():
            return "br", path.with_suffix(path.suffix + ".br")
        if "gzip" in accepted and path.with_suffix(path.suffix + ".gz").is_file():
            return "gzip", path.with_suffix(path.suffix + ".gz")
        return "", None


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--bind", default="127.0.0.1")
    parser.add_argument("--port", type=int, default=8080)
    parser.add_argument(
        "--directory",
        default=str(Path(__file__).resolve().parent),
    )
    args = parser.parse_args()
    root = os.path.abspath(args.directory)
    handler = functools.partial(Handler, directory=root)
    server = http.server.ThreadingHTTPServer((args.bind, args.port), handler)
    print(f"Serving {root} on http://{args.bind}:{args.port}/")
    server.serve_forever()


if __name__ == "__main__":
    main()
