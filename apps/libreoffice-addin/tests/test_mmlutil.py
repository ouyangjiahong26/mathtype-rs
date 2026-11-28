"""Unit tests for the MathML namespace normalisation.

mt-mathml writes prefixed elements (`<m:math xmlns:m="...">`); LibreOffice's
MathML import only accepts the default namespace (the headless tests prove the
prefixed form loads as something that is not a Math document). The
normalisation is pure string work: element names carry the prefix, attribute
names and escaped text never do.
"""

import unittest

from mathtyper.mmlutil import strip_semantics, to_default_namespace

PREFIXED = (
    '<m:math xmlns:m="http://www.w3.org/1998/Math/MathML" display="block">'
    "<m:mrow><m:mfrac><m:mi>a</m:mi><m:mi>b</m:mi></m:mfrac>"
    '<m:mspace width="1em"/><m:mtext>a&lt;m:b</m:mtext></m:mrow>'
    "</m:math>"
)


class NormaliseTests(unittest.TestCase):
    def test_element_prefixes_become_the_default_namespace(self):
        out = to_default_namespace(PREFIXED)

        self.assertIn('<math xmlns="http://www.w3.org/1998/Math/MathML"', out)
        self.assertNotIn("m:math", out)
        self.assertNotIn("<m:", out)
        self.assertNotIn("</m:", out)
        self.assertIn("<mfrac>", out)
        self.assertIn("</mfrac>", out)
        self.assertIn("<mspace width=\"1em\"/>", out)

    def test_escaped_text_is_untouched(self):
        out = to_default_namespace(PREFIXED)

        self.assertIn("<mtext>a&lt;m:b</mtext>", out)

    def test_already_default_documents_pass_through(self):
        doc = '<math xmlns="http://www.w3.org/1998/Math/MathML"><mrow/></math>'

        self.assertEqual(to_default_namespace(doc), doc)


# LibreOffice's Math export wraps the formula in <semantics> plus an
# <annotation> carrying the StarMath source; the bridge rejects <semantics>.
SEMANTIC = (
    '<math xmlns="http://www.w3.org/1998/Math/MathML" display="block">\n'
    " <semantics>\n"
    "  <mrow>\n"
    "   <mfrac><mi>a</mi><mi>b</mi></mfrac>\n"
    "  </mrow>\n"
    '  <annotation encoding="StarMath 5.0">{a over b}</annotation>\n'
    " </semantics>\n"
    "</math>"
)


class StripSemanticsTests(unittest.TestCase):
    def test_the_semantics_wrapper_disappears_and_the_body_stays(self):
        out = strip_semantics(SEMANTIC)

        self.assertNotIn("<semantics>", out)
        self.assertNotIn("</semantics>", out)
        self.assertNotIn("<annotation", out)
        self.assertIn("<mfrac><mi>a</mi><mi>b</mi></mfrac>", out)
        self.assertIn("<math xmlns=", out)
        self.assertIn("</math>", out)

    def test_a_plain_document_passes_through(self):
        doc = '<math xmlns="http://www.w3.org/1998/Math/MathML"><mrow/></math>'

        self.assertEqual(strip_semantics(doc), doc)


if __name__ == "__main__":
    unittest.main()
