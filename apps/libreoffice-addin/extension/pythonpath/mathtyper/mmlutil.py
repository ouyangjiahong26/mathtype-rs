"""MathML string helpers shared by the writer glue."""

import re

DEFAULT_NAMESPACE = "http://www.w3.org/1998/Math/MathML"

# LibreOffice's Math export wraps the body in <semantics> with an <annotation>
# carrying the StarMath source; the bridge rejects <semantics>, so the wrapper
# comes off before the bytes travel back.
_SEMANTICS = re.compile(r"<semantics>|</semantics>")
_ANNOTATION = re.compile(r"<annotation\b[^>]*>.*?</annotation>", re.DOTALL)


def to_default_namespace(mathml):
    """Rewrite prefixed Presentation MathML into the default namespace form.

    mt-mathml writes `<m:math xmlns:m="...">`; LibreOffice's importer accepts
    only the unprefixed form. Element names carry the prefix, escaped text and
    attribute names never do, so a plain replacement is safe.
    """
    marker = 'xmlns:m="' + DEFAULT_NAMESPACE + '"'
    if marker not in mathml:
        return mathml
    return (
        mathml
        .replace(marker, 'xmlns="' + DEFAULT_NAMESPACE + '"')
        .replace("<m:", "<")
        .replace("</m:", "</")
    )


def strip_semantics(mathml):
    """Remove LibreOffice's <semantics>/<annotation> wrapper, keeping the body."""
    without = _ANNOTATION.sub("", mathml)
    return _SEMANTICS.sub("", without)
