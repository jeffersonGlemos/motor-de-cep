---
title: "API HTTP"
parent: Arquitetura
nav_order: 3
---

# API HTTP (`cep servir`)

`GET /cep/01310100` responde JSON direto do [modo em memória](modo-em-memoria.md). O servidor é próprio, sem framework, escrito sobre `mio` (laço de eventos) e `socket2` (opções do socket). Código: `motor/src/servidor.rs`.

```sh
cep servir --arquivo base.cep --endereco 127.0.0.1:8080 --threads 4
```

Padrões: endereço `127.0.0.1:8080` e uma thread por núcleo disponível. A carga lê o arquivo, monta o modo em memória (cerca de 29 MB) e solta o mmap; o arquivo pode até ser apagado depois.

## Contrato

### Rota

`GET /cep/<cep>` (ou `HEAD`). O CEP tem 8 dígitos, com ou sem hífen na 6ª posição (`01310100`, `01310-100`). Tudo depois de `?` é ignorado.

### Respostas

| Status | Quando | Corpo |
| :-- | :-- | :-- |
| 200 | CEP com endereço | `{"cep","logradouro","complemento","bairro","cidade","uf"}` |
| 200 | CEP geral (só a faixa do município) | `{"cep","cidade","uf"}` |
| 400 | CEP que não tem 8 dígitos | `{"erro":"CEP inválido: use 8 dígitos"}` |
| 400 | requisição com corpo (`Content-Length` ou `Transfer-Encoding`) | `{"erro":"requisição com corpo"}`, fecha |
| 400 | linha de requisição sem método, alvo e versão | `{"erro":"requisição inválida"}`, fecha |
| 404 | CEP que não existe nem cai numa faixa | `{"erro":"CEP não encontrado"}` |
| 404 | caminho fora de `/cep/` | `{"erro":"use /cep/00000000"}` |
| 405 | método diferente de GET e HEAD | `{"erro":"só GET"}`, com `Allow: GET, HEAD` |
| 431 | cabeçalho com mais de 8 KB sem terminar | `{"erro":"requisição grande demais"}`, fecha |
| 505 | versão diferente de HTTP/1.0 e HTTP/1.1 | `{"erro":"só HTTP/1.x"}`, fecha |

Exemplos reais (2026-12-12, sobre o arquivo de 6.740.232 B):

```
$ curl -i http://127.0.0.1:8080/cep/01310-100
HTTP/1.1 200 OK
Content-Type: application/json; charset=utf-8
Content-Length: 145

{"cep":"01310100","logradouro":"Avenida Paulista","complemento":"de 612 a 1510 - lado par","bairro":"Bela Vista","cidade":"São Paulo","uf":"SP"}

$ curl http://127.0.0.1:8080/cep/37800000
{"cep":"37800000","cidade":"Guaxupé","uf":"MG"}

$ curl -i http://127.0.0.1:8080/cep/00000000
HTTP/1.1 404 Not Found
…
{"erro":"CEP não encontrado"}
```

### Formato do JSON

- `cep`: sempre 8 dígitos, sem hífen, como string (preserva o zero à esquerda).
- `logradouro`, `complemento`, `bairro`, `cidade`, `uf`: strings em UTF-8, com acento, como vieram da base. `complemento` é `""` na maioria dos CEPs.
- A resposta de CEP geral não tem as chaves `logradouro`, `complemento` e `bairro`. Quem consome distingue os dois casos pela presença de `logradouro`.
- Erros: `{"erro": "<mensagem em pt-BR>"}`.
- Escape: aspas, barra invertida e caracteres de controle (`\n`, `\t`, `\u00XX`).
- Cabeçalhos: só `Content-Type: application/json; charset=utf-8`, `Content-Length`, `Allow` (no 405) e `Connection: close` quando a conexão vai fechar. Não há `Date`, `Server`, CORS nem cache.

### Conexões

- HTTP/1.1 mantém a conexão aberta, salvo `Connection: close`. HTTP/1.0 fecha, salvo `Connection: keep-alive`.
- **Pipelining:** várias requisições no mesmo envio são respondidas todas, em ordem. Por isso uma requisição com corpo é recusada e a conexão fechada: aceitar um corpo sem lê-lo desalinharia as requisições seguintes.
- Se o cliente fecha a escrita, o servidor responde o que já chegou e fecha.

## Desenho

![Uma thread por núcleo, cada uma com seu socket na mesma porta, consultando o modo em memória sem trava; 468 mil requisições por segundo num núcleo](imagens/infografico-api.png)

```mermaid
%% título: uma thread por núcleo, cada uma com seu socket na mesma porta
flowchart LR
  K["kernel<br/>SO_REUSEPORT reparte as conexões novas"] --> T1["thread 1<br/>laço de eventos (mio)"]
  K --> T2["thread 2<br/>laço de eventos (mio)"]
  K --> TN["thread N<br/>laço de eventos (mio)"]
  T1 --> Q["Arc&lt;Quente&gt;<br/>só leitura, sem trava"]
  T2 --> Q
  TN --> Q
```

- **Uma thread por núcleo, cada uma com o seu socket na mesma porta** (`SO_REUSEPORT`). O kernel reparte as conexões novas entre os sockets: não há `accept` disputado nem fila comum. Os sockets abrem antes das threads, então um erro de porta aparece já na inicialização.
- **Um laço de eventos por thread** (mio: kqueue no macOS, epoll no Linux). Uma thread atende milhares de conexões; nenhuma conexão muda de thread, então nada é compartilhado para escrita.
- **O motor é só leitura** (`Arc<Quente>`): as threads consultam ao mesmo tempo, sem trava.
- **Sem alocar por requisição.** `Quente::buscar` devolve fatias que apontam para a memória do motor, e o JSON é escrito direto no buffer de saída da conexão, que é reaproveitado. Os únicos bytes copiados são os da resposta.
- **HTTP/1.1 mínimo.** Só GET e HEAD, keep-alive por padrão e pipelining. `TCP_NODELAY` ligado em toda conexão. Backlog de escuta de 4.096.
- O interesse em escrita só é registrado no poll quando sobrou resposta para mandar.

## Desempenho

Do [benchmark](../benchmarks/README.md#api-http) de 2026-12-12:

| Cenário | Vazão |
| :-- | :-- |
| Linux (OrbStack, Apple M4), wrk, 256 conexões, servidor em 1 núcleo (mediana de 3 rodadas) | 468.265 req/s, p50 0,51 ms |
| idem, 2 núcleos | 678.784 req/s, p50 0,28 ms |
| idem, 4 núcleos | 693.442 req/s (o gerador, em 6 núcleos, satura antes) |
| Linux, pipeline de 16, 1 núcleo / 2 núcleos | 1,46 milhão / 2,28 milhões de req/s |
| macOS, sem pipeline | ~140 mil req/s, limitado pelo TCP de loopback |
| Linux, k6, 256 VUs | 78 mil req/s, limitado pelo k6 (servidor a 41% de um núcleo) |

## Limites conhecidos

- Sem TLS, autenticação, limite de taxa ou log de acesso: a ideia é ficar atrás de um proxy reverso.
- Sem recarga da base com o servidor no ar: trocar a base hoje é reiniciar o processo. O plano é reconstruir o arquivo inteiro e trocá-lo de forma atômica (`rename`), como já fazem os SDKs com `recarregar()`.
- Sem rotas de busca por endereço ou por cidade: só CEP → endereço.

## Testes

`cargo test` em `motor/` sobe o laço numa porta livre e manda quatro requisições num só envio (endereço com aspas no nome, CEP geral com hífen, CEP inexistente e CEP inválido com `Connection: close`), conferindo status, JSON, ordem e o fechamento. Há também testes da leitura do CEP, do escape de JSON e do cabeçalho `Connection`.
