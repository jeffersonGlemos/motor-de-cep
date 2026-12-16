# lib/

Ponha aqui a biblioteca nativa da sua plataforma (`libcep.so`, `libcep.dylib` ou `cep.dll`), compilada em `cep-ffi` (`cargo build --release`). O SDK procura nesta pasta depois de `Biblioteca::usar()` e da variável `CEP_LIB`. Os binários ficam fora do git (ver `.gitignore`).
