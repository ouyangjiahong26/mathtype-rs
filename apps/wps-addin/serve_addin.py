#!/usr/bin/env python3
"""Serve the MathTypeRs WPS add-in over loopback without client-side caching.

WPS loads the add-in from a local HTTP address. Its embedded browser caches
responses that carry no cache headers, and a cached copy keeps running after the
add-in is upgraded to a new version. Every response therefore carries
Cache-Control: no-store, so a restart of WPS always loads the files the server
has now. The server exposes the add-in directory only.
"""

import argparse
import functools
import http.server


class AddinRequestHandler(http.server.SimpleHTTPRequestHandler):
    def end_headers(self):
        self.send_header('Cache-Control', 'no-store')
        super().end_headers()


def main(argv=None):
    parser = argparse.ArgumentParser(
        description='Serve the MathTypeRs WPS add-in over loopback.')
    parser.add_argument('--port', type=int, required=True,
                        help='port to listen on, 0 lets the system choose one')
    parser.add_argument('--directory', required=True,
                        help='the add-in directory to expose')
    args = parser.parse_args(argv)

    handler = functools.partial(AddinRequestHandler, directory=args.directory)
    server = http.server.ThreadingHTTPServer(('127.0.0.1', args.port), handler)
    print(f'serving {args.directory} on http://127.0.0.1:{server.server_port}/', flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
