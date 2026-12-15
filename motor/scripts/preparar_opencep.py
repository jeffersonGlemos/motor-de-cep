#!/usr/bin/env python3
"""Prepara a base do OpenCEP (github.com/SeuAliado/OpenCEP, licença MIT) para o motor.

Uso:
  python3 -I motor/scripts/preparar_opencep.py ./dados-opencep

Baixa a versão 2.0.1 (v1.zip, um JSON por CEP) se ainda não estiver na pasta e escreve:
  ceps.tsv        cep, logradouro, bairro, município (IBGE), geral (1 = sem logradouro), 0, complemento
  municipios.tsv  código IBGE, nome, UF

O CEP vem do nome do arquivo, que é o CEP que a API serve: na 2.0.1, 69310188.json traz por
engano "70864-040" dentro, o que faria um CEP sumir (o handoff contava 1.209.313).
"""

import json
import hashlib
import sys
import urllib.request
import zipfile
from pathlib import Path

URL = "https://github.com/SeuAliado/OpenCEP/releases/download/2.0.1/v1.zip"
# SHA-256 do v1.zip da versão 2.0.1 usado em todas as medições do projeto: garante que quem
# reproduz mede a mesma base.
SHA256 = "cffa33783b7cb2bec060acd499eb8356698918efdc79238708aac46fcce9e62d"


def main():
    pasta = Path(sys.argv[1])
    pasta.mkdir(parents=True, exist_ok=True)
    zipado = pasta / "v1.zip"
    if not zipado.exists():
        print(f"baixando {URL}")
        urllib.request.urlretrieve(URL, zipado)
    h = hashlib.sha256()
    with open(zipado, "rb") as f:
        for bloco in iter(lambda: f.read(1 << 20), b""):
            h.update(bloco)
    if h.hexdigest() != SHA256:
        sys.exit(f"{zipado}: SHA-256 {h.hexdigest()} difere do esperado {SHA256} (download incompleto ou outra versão)")
    z = zipfile.ZipFile(zipado)
    nomes = sorted(n for n in z.namelist() if n.endswith(".json"))
    municipios = {}
    divergentes = gerais = 0
    with open(pasta / "ceps.tsv", "w", encoding="utf-8") as saida:
        for n in nomes:
            d = json.loads(z.read(n))
            cep = n.rsplit("/", 1)[-1][:-5]
            assert len(cep) == 8 and cep.isdigit(), n
            if d["cep"].replace("-", "") != cep:
                divergentes += 1
            logradouro = d.get("logradouro", "").strip()
            complemento = d.get("complemento", "").strip()
            unidade = d.get("unidade", "").strip()
            if unidade:  # grandes usuários: o nome da unidade vai junto do complemento
                complemento = f"{complemento} · {unidade}" if complemento else unidade
            ibge = d["ibge"].strip()
            municipios.setdefault(ibge, (d["localidade"].strip(), d["uf"].strip()))
            gerais += not logradouro
            campos = [str(int(cep)), logradouro, d.get("bairro", "").strip(), ibge,
                      "0" if logradouro else "1", "0", complemento]
            assert not any("\t" in c or "\n" in c for c in campos), n
            saida.write("\t".join(campos) + "\n")
    with open(pasta / "municipios.tsv", "w", encoding="utf-8") as saida:
        for ibge, (nome, uf) in sorted(municipios.items()):
            saida.write(f"{ibge}\t{nome}\t{uf}\n")
    print(f"{len(nomes)} CEPs ({gerais} gerais, {divergentes} com CEP interno diferente do arquivo), "
          f"{len(municipios)} municípios")


if __name__ == "__main__":
    main()
