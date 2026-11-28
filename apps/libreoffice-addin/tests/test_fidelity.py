"""Fidelity tests: the full conversion chain with the real bridge.

latex -> bridge (latex->mathml) -> LibreOffice Math object -> odt-style export
(bridge mathml->latex) must preserve the formula structure. These demand
soffice, python3-uno and a built mathtype-rs binary; elsewhere they skip with
a reason.
"""

import re
import unittest

from uno_harness import SofficeCase, skip_unless_uno, start_bridge


def latex_of(bridge, mathml_bytes):
    return bridge.convert(mathml_bytes, "mathml", "latex").strip()


def squash(text):
    return re.sub(r"\s+", "", text)


class FidelityTests(SofficeCase):
    def setUp(self):
        super().setUp()
        skip_unless_uno(self)
        from mathtyper.writer import WriterGlue

        self.process, self.bridge = start_bridge()
        self.addCleanup(self.process.stop)
        self.writer = WriterGlue(self.ctx)
        self.doc = self.new_writer_document()

    def insert_and_read_back(self, latex):
        mathml = self.bridge.convert(latex.encode("utf-8"), "latex", "mathml")
        formula = self.writer.mathml_to_formula_text(mathml.encode("utf-8"))
        obj = self.writer.insert_math_object(self.doc, formula)
        exported = self.writer.export_object_mathml(obj)
        return latex_of(self.bridge, exported)

    def test_fraction_survives_the_roundtrip(self):
        self.assertEqual(
            squash(self.insert_and_read_back("\\frac{a}{b}")), "\\frac{a}{b}"
        )

    def test_superscript_survives_the_roundtrip(self):
        # mt-tex writes x^{2}; the exported MathML says the same thing and the
        # bridge renders the exponent without braces. Same structure, both
        # accepted LaTeX, so the shorter form is the expectation.
        self.assertEqual(squash(self.insert_and_read_back("x^2")), "x^2")

    def test_radical_survives_the_roundtrip(self):
        self.assertEqual(squash(self.insert_and_read_back("\\sqrt{x}")), "\\sqrt{x}")


if __name__ == "__main__":
    unittest.main()
