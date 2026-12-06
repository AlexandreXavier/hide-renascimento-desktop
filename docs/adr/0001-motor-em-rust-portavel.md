# Um motor em Rust portável, traduzido do HideCore em Swift

A HIDE para Mac corre em Mac Apple silicon e Intel a partir do macOS 12. O motor é escrito em Rust para poder servir mais tarde uma HIDE para Windows ou Linux, embora a primeira versão seja só para Mac. O crate `hide-core` não usa nada da Apple: abrir imagens e guardar a identidade e os contactos ficam atrás de traits, que o `hide-macos` implementa com o ImageIO e o Keychain. O Rust é uma tradução do HideCore da HIDE para iPhone e iPad, que é código próprio, e não do JavaScript da HIDE web, que é AGPL (ADR-0001 da HIDE para iPhone e iPad).

## Opções consideradas

- **Reutilizar o HideCore numa app para Mac em Swift.** Era o caminho mais curto, mas prendia o motor às plataformas da Apple, e o pacote declara o macOS 15 como mínimo, porque usa APIs que não existem no macOS 12.
- **Um só motor em Rust para todas as HIDE**, que substituísse também o HideCore no iPhone e o motor da web através de WASM. Continua possível mais tarde, mas mexia agora em duas HIDE que funcionam.
- **Chamar o ImageIO e o Keychain diretamente no motor.** Era mais simples hoje, mas o motor deixava de ser portável.

## Consequências

- O documento de formato da HIDE web continua a ser o contrato das três HIDE. Um valor de que o Rust precise e que lá não esteja é acrescentado primeiro ao documento.
- As imagens de teste e os vetores NIP-44 são copiados do repositório da HIDE para iPhone e iPad. A compatibilidade prova-se trocando imagens nos dois sentidos com as outras duas HIDE.
- O ImageIO faz no Mac o que já faz no iPhone: abre capas em qualquer formato, incluindo HEIC, e lê JPEG convertido para sRGB. O código próprio em Rust faz o que é código próprio em Swift: o leitor e o escritor de PNG e o DCT. Uma HIDE para Windows ou Linux terá de trazer os seus descodificadores e provar que leem as mesmas imagens.
- A criptografia usa a crate `secp256k1`, sobre a mesma libsecp256k1, e as crates `sha2`, `hkdf`, `hmac` e `chacha20` da RustCrypto, em versões exatas. Só entram dependências com licenças MIT, Apache, BSD ou CC0, porque a App Store não é compatível com a (A)GPL nem, na prática, com a LGPL. Fora da App Store, o ADR-0006 aceita bibliotecas LGPL do sistema ligadas dinamicamente. A única exceção são as tabelas de dados Unicode que vêm dentro do `regex-syntax` e da biblioteca padrão do Rust: têm as licenças permissivas da Unicode, que figuram nos avisos de «Acerca da HIDE».
- O `hide-core` proíbe `unsafe`.
