# A interface em AppKit chamado a partir de Rust, num projeto Xcode que só empacota

A interface usa o AppKit através das crates `objc2`. Assim é nativa no macOS 12: controlos do sistema, VoiceOver, acentos, arrastar e largar, o menu Partilhar e as ligações universais. Um projeto Xcode serve só de invólucro. Um `main` de poucas linhas chama a biblioteca Rust, e uma fase de compilação corre o `cargo` para arm64 e x86_64 e junta os dois. O Xcode assina, inclui o perfil e os entitlements, compila o ícone e os textos, arquiva e envia para a loja, e contém o alvo dos testes de interface.

## Opções consideradas

- **Tauri.** A interface seria em HTML e JS dentro do WebKit, com as integrações com o Mac feitas por plugins. Não se pode reutilizar o código da HIDE web, que é AGPL, só o desenho.
- **Slint, egui ou iced.** Desenham a interface em Rust, sem aspeto nativo e com acessibilidade e arrastar e largar mais fracos.
- **Interface em Swift com o motor em Rust.** A app deixava de ser em Rust.
- **Só `cargo` e scripts próprios**, sem Xcode. Montar o `.app`, assinar e enviar para a loja teria de ser escrito e mantido à mão.

## Consequências

- Chamar o AppKit a partir de Rust exige `unsafe`, que fica só no `hide-macos` e no `hide-app`.
- As crates `objc2` são geradas a partir do SDK atual e não verificam a versão do sistema. Uma API mais recente que o macOS 12 precisa de uma verificação em tempo de execução. Por isso, antes de cada versão, a app é aberta numa máquina virtual com macOS 12.
- Os textos vêm do `Localizable.xcstrings` da HIDE para iPhone e iPad, copiado com as mesmas chaves e lido através do `NSBundle`.
- Os testes de interface usam XCUITest, com os mesmos identificadores de acessibilidade do iPhone. O `release.sh` é adaptado do iPhone para `generic/platform=macOS`.
