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
ADDIN_PREFIX = '/MathTypeRs_1.3.2'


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
        with open(os.path.join(self.addin, 'ribbon.xml'), 'w', encoding='utf-8') as f:
            f.write('<ribbon></ribbon>\n')
        with open(os.path.join(self.addin, 'dialog.html'), 'w', encoding='utf-8') as f:
            f.write('<!DOCTYPE html><title>dialog</title>\n')
        os.mkdir(os.path.join(self.addin, 'images'))
        with open(os.path.join(self.addin, 'images', 'check_bridge.png'), 'wb') as f:
            f.write(b'\x89PNG\r\n\x1a\n')
        # Siblings of the add-in directory, the way authaddin.json and publish.xml
        # sit next to it. The server must never reach them.
        with open(os.path.join(self.root.name, 'authaddin.json'), 'w', encoding='utf-8') as f:
            f.write('{"wps": {}}\n')
        with open(os.path.join(self.root.name, 'publish.xml'), 'w', encoding='utf-8') as f:
            f.write('<jsplugins></jsplugins>\n')

        self.proc = subprocess.Popen(
            [sys.executable, SERVE_SCRIPT, '--port', '0', '--directory', self.addin,
             '--prefix', ADDIN_PREFIX],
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

    def test_every_add_in_resource_is_served_without_client_side_caching(self):
        for path in ('/', '/index.html', '/main.js', '/js/main.js',
                     '/ribbon.xml', '/dialog.html', '/images/check_bridge.png',
                     f'{ADDIN_PREFIX}/', f'{ADDIN_PREFIX}/index.html',
                     f'{ADDIN_PREFIX}/main.js', f'{ADDIN_PREFIX}/js/main.js',
                     f'{ADDIN_PREFIX}/ribbon.xml', f'{ADDIN_PREFIX}/dialog.html',
                     f'{ADDIN_PREFIX}/images/check_bridge.png'):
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
        for name in ('authaddin.json', 'publish.xml'):
            for path in (f'/{name}', f'/../{name}', f'/%2e%2e/{name}', f'/..%2f{name}',
                         f'{ADDIN_PREFIX}/../{name}', f'{ADDIN_PREFIX}/%2e%2e/{name}',
                         f'{ADDIN_PREFIX}/..%2f{name}'):
                with self.subTest(path=path):
                    response, body = self.get(path)
                    self.assertEqual(404, response.status)
                    self.assertNotIn(b'jsplugins', body)
                    self.assertNotIn(b'wps', body)


if __name__ == '__main__':
    unittest.main()
