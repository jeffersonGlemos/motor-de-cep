"""Monta o PowerPoint da apresentação: um slide por imagem, com a fala do roteiro nas notas.

Uso: python3 scripts/montar_pptx.py <pasta com NN-<id>.png> docs/apresentacao/roteiro.md <saida.pptx>
Precisa do python-pptx (pip install python-pptx).
"""

import re
import sys
from pathlib import Path

from pptx import Presentation
from pptx.util import Emu

pasta, roteiro, saida = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
imagens = sorted(pasta.glob("[0-9][0-9]-*.png"))

# Seções "## 5. Título" ou "## 11 a 17. Título": a fala de cada slide (ou de uma faixa de slides).
falas = {}
for cab, corpo in re.findall(r"^## (.+?)\n(.*?)(?=^## |\Z)", roteiro.read_text(encoding="utf-8"), re.M | re.S):
    m = re.match(r"(\d+)(?: a (\d+))?\. (.*)", cab)
    if not m:
        continue
    ini, fim = int(m.group(1)), int(m.group(2) or m.group(1))
    texto = "\n".join(l.removeprefix("> ").removeprefix(">") for l in corpo.strip().splitlines())
    texto = re.sub(r"\*\*(.+?)\*\*", r"\1", texto).replace("`", "")
    for n in range(ini, fim + 1):
        falas[n] = f"{m.group(3)}\n\n{texto}"

p = Presentation()
p.slide_width, p.slide_height = Emu(12192000), Emu(6858000)  # 16:9
for n, img in enumerate(imagens, start=1):
    s = p.slides.add_slide(p.slide_layouts[6])
    s.shapes.add_picture(str(img), 0, 0, width=p.slide_width, height=p.slide_height)
    s.notes_slide.notes_text_frame.text = falas.get(n, "")
p.save(saida)
print(f"{saida}: {len(imagens)} slides, {sum(1 for n in range(1, len(imagens) + 1) if n in falas)} com fala")
