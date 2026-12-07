"""Behaviour of the loopback static server that ships the WPS add-in.

The add-in files are served over HTTP from 127.0.0.1. WPS's embedded browser
caches responses that carry no cache headers, and a cached copy keeps running
after the add-in is upgraded. The server therefore has to forbid client-side
caching, and it must not read files outside the add-in directory.
"""

import http.client
import os
import re
import subprocess
import sys
import tempfile
import unittest

SERVE_SCRIPT = os.path.join(os.path.dirname(__file__), 'serve_addin.py')


class ServeAddinTests(unittest.TestCase):
    def setUp(self):
        self.root = tempfile.TemporaryDirectory()
        self.addin = os.path.join(self.root.name, 'MathTypeRs_1.3.2')
        os.mkdir(self.addin)
        with open(os.path.join(self.addin, 'main.js'), 'w', encoding='utf-8') as f:
            f.write('var ADDIN_VERSION = "1.3.2";\n')
        os.mkdir(os.path.join(self.addin, 'js'))
        with open(os.path.join(self.addin, 'js', 'main.js'), 'w', encoding='utf-8') as f:
            f.write('var ADDIN_VERSION = "1.3.2";\n')
        with open(os.path.join(self.addin, 'index.html'), 'w', encoding='utf-8') as f:
            f.write("<script src='js/main.js'></script>\n")
        # A sibling of the add-in directory, the way authaddin.json and publish.xml
        # sit next to it. The server must never reach it.
        with open(os.path.join(self.root.name, 'authaddin.json'), 'w', encoding='utf-8') as f:
            f.write('{"wps": {}}\n')

        self.proc = subprocess.Popen(
            [sys.executable, SERVE_SCRIPT, '--port', '0', '--directory', self.addin],
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
            text=True,
        )
        line = self.proc.stdout.readline()
        match = re.search(r'http://127\.0\.0\.1:(\d+)/', line)
        if not match:
            self.proc.kill()
            self.fail(f'the server did not announce its port: {line!r}')
        self.port = int(match.group(1))

    def tearDown(self):
        self.proc.terminate()
        self.proc.communicate(timeout=10)
        self.root.cleanup()

    def get(self, path):
        conn = http.client.HTTPConnection('127.0.0.1', self.port, timeout=5)
        try:
            conn.request('GET', path)
            response = conn.getresponse()
            return response, response.read()
        finally:
            conn.close()

    def test_the_add_in_script_is_served_without_client_side_caching(self):
        response, body = self.get('/js/main.js')

        self.assertEqual(200, response.status)
        self.assertIn('no-store', response.getheader('Cache-Control', ''))
        self.assertIn(b'ADDIN_VERSION', body)

    def test_the_page_and_the_ribbon_are_served_without_client_side_caching(self):
        for path in ('/', '/index.html'):
            with self.subTest(path=path):
                response, _ = self.get(path)
                self.assertEqual(200, response.status)
                self.assertIn('no-store', response.getheader('Cache-Control', ''))

    def test_the_script_keeps_its_content_type(self):
        response, _ = self.get('/js/main.js')

        self.assertIn('javascript', response.getheader('Content-Type', ''))

    def test_a_missing_file_is_not_found(self):
        response, _ = self.get('/missing.js')

        self.assertEqual(404, response.status)

    def test_a_sibling_of_the_add_in_directory_is_not_served(self):
        for path in ('/../authaddin.json', '/%2e%2e/authaddin.json', '/..%2fauthaddin.json'):
            with self.subTest(path=path):
                response, body = self.get(path)
                self.assertEqual(404, response.status)
                self.assertNotIn(b'wps', body)


if __name__ == '__main__':
    unittest.main()
