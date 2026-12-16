# cep-motor

Motor de CEP em Rust: a base nacional inteira num único arquivo compacto (`.cep`), consultada direto dos bytes. Crate `cep-motor` (biblioteca) e binário `cep` (linha de comando).

```sh
cargo build --release     # motor/target/release/cep
cargo test --release
```

A documentação completa (comandos, modos de consulta, API HTTP e biblioteca) está em [`docs/motor.md`](../docs/motor.md), que também é publicada no site do projeto. Para baixar a base e reproduzir tudo, use o [`reproduzir.sh`](../reproduzir.sh) na raiz.

Como o arquivo funciona por dentro: [arquitetura](../docs/arquitetura/README.md). Para usar o motor de outras linguagens, veja a ABI em C em [`cep-ffi/`](../cep-ffi/README.md) e os SDKs de C#, Java, Node.js e PHP em [`sdks/`](../sdks/README.md).
