#!/usr/bin/env python3
"""Serve the MathTypeRs WPS add-in over loopback without client-side caching.

WPS loads the add-in from a local HTTP address. Its embedded browser caches
responses that carry no cache headers, and a cached copy keeps running after the
add-in is upgraded to a new version. Every response therefore carries
Cache-Control: no-store. The installed publish.xml URL also carries the version
as a path prefix, so an upgrade asks for a different URL and cannot be answered
from an entry cached under the previous version.

The add-in directory is served at the root and under the prefix. The root keeps
the documented health checks working; the prefix is the address WPS loads. The
server exposes the add-in directory only.
"""

import argparse
import functools
import http.server


class AddinRequestHandler(http.server.SimpleHTTPRequestHandler):
    def __init__(self, *args, prefix='', **kwargs):
        self.prefix = prefix.rstrip('/')
        super().__init__(*args, **kwargs)

    def translate_path(self, path):
        if self.prefix:
            request_path = path.split('?', 1)[0].split('#', 1)[0]
            if request_path == self.prefix or request_path.startswith(self.prefix + '/'):
                path = request_path[len(self.prefix):] or '/'
        return super().translate_path(path)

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
    parser.add_argument('--prefix', default='',
                        help='URL path prefix that maps to the add-in directory')
    args = parser.parse_args(argv)
    if args.prefix:
        if not args.prefix.startswith('/') or '..' in args.prefix.split('/'):
            parser.error('--prefix must be an absolute URL path without ".."')
        args.prefix = args.prefix.rstrip('/')

    handler = functools.partial(AddinRequestHandler, directory=args.directory,
                                prefix=args.prefix)
    server = http.server.ThreadingHTTPServer(('127.0.0.1', args.port), handler)
    print(f'serving {args.directory} on http://127.0.0.1:{server.server_port}{args.prefix}/',
          flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()
    return 0


if __name__ == '__main__':
    raise SystemExit(main())
