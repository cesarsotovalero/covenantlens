"""Sets terms.txt as a PDF file: python3 examples/bond/pdf.py web/public/example.pdf (needs reportlab)."""

import sys
from html import escape
from pathlib import Path

from reportlab.lib.styles import ParagraphStyle
from reportlab.platypus import Paragraph, SimpleDocTemplate

text = ParagraphStyle("text", fontName="Times-Roman", fontSize=11, leading=15, spaceAfter=7)
point = ParagraphStyle("point", text, leftIndent=24)
heading = ParagraphStyle("heading", text, fontName="Times-Bold", fontSize=13, spaceBefore=14, keepWithNext=True)

story = []
for line in (Path(__file__).parent / "terms.txt").read_text().splitlines():
    if line.startswith("# "):
        story.append(Paragraph(escape(line[2:]), heading))
    elif line:
        story.append(Paragraph(escape(line), point if line.startswith("(") else text))
SimpleDocTemplate(sys.argv[1], title="Terms of a made-up bond", invariant=1, margin=70).build(story)
