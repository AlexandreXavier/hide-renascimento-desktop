# Tauri em Windows e Linux, ligado dinamicamente às bibliotecas do sistema

A HIDE para Windows e a HIDE para Linux, ambas x64, partilham uma única interface em Tauri 2. Essa interface é escrita em TypeScript simples com Vite e chama o `hide-core` através de um crate `hide-tauri`. A app usa a vinculação dinâmica, que é o padrão do mercado: liga-se como bibliotecas partilhadas à webview do sistema (WebView2 no Windows, WebKitGTK 4.1 no Linux), à glibc e às DLL do Windows. O nosso Rust continua compilado dentro do executável, como no Mac.

Fora da App Store, a regra do ADR-0001 que exclui a LGPL deixa de ser necessária. Uma biblioteca LGPL ligada dinamicamente, como a WebKitGTK, cumpre a licença. Nas dependências que compilamos para dentro da app continuam a entrar só licenças MIT, Apache, BSD, ISC ou CC0. A (A)GPL continua excluída em todas as HIDE.

O Tauri traz as tabelas Unicode dos crates ICU (`icu_*`, `zerovec`, `yoke`, `tinystr` e outros da mesma família) e do `unicode-ident`, que estão sob a licença Unicode-3.0. É permissiva, aprovada pela OSI, e só pede que se mantenha o aviso. O dono aceitou-a como exceção para esses dados, tal como o ADR-0001 aceita a Unicode-DFS-2016 do `regex-syntax`. As notas de licença da app mostram o aviso.

## Opções consideradas

- **Interface nativa em cada sistema**, com Win32/WinUI no Windows e GTK4 no Linux, como o AppKit no Mac (ADR-0003). Eram duas interfaces para escrever e manter, para um público mais pequeno que o do Mac.
- **iced ou egui**: uma só interface em Rust, mas sem aspeto nativo e com acessibilidade mais fraca.
- **Executável estático com musl**: corre em qualquer Linux, mas não é o que o mercado espera e não serve para uma webview do sistema.
- **O motor como biblioteca partilhada própria** (`hide-core.dll`, `libhide_core.so`) com interface C. Só compensaria se outros programas usassem o motor.
- **Tirar as tabelas Unicode-3.0 do binário** com substitutos feitos por nós: o `urlpattern` do Tauri precisa das tabelas exatas de identificadores Unicode, e essas tabelas são elas próprias dados Unicode-3.0.
- **Copiar a interface da HIDE web**: não é possível, porque é AGPL. Só se reaproveita o desenho.

## Consequências

- A interface é nova e segue a estrutura da HIDE para Mac: uma janela com as mesmas secções e Ctrl em vez de ⌘. As imagens entram por Abrir, arrastar ou colar, e o resultado sai por Guardar PNG, Copiar ou arrastar, sem folha de partilha do sistema.
- Os textos em pt-PT, inglês e espanhol são convertidos do `Localizable.xcstrings` durante a compilação. A língua segue a do sistema.
- Sistemas suportados: Windows 10 e 11, onde o instalador garante a WebView2. No Linux, Ubuntu 22.04+, Debian 12+ e Fedora 38+. A compilação para Linux é feita em Ubuntu 22.04, para que a ligação à glibc sirva também as distribuições mais recentes.
- Formatos: `setup.exe` por utilizador e sem administrador. Na 6.0 sai sem assinatura: não há certificado gratuito para uma app paga vendida por uma pessoa em Portugal, e o dono decidiu não o comprar. O Windows mostra o aviso do SmartScreen com «Editor desconhecido», e a página de suporte explica como avançar. O workflow já assina quando houver um certificado. No Linux, `.deb` e `.rpm` que declaram a WebKitGTK como dependência. Não há AppImage, porque embala as bibliotecas e contraria a vinculação dinâmica.
- Os testes de interface usam WebDriver (`tauri-driver`) e correm em CI em Windows e Ubuntu, com os cenários dos XCUITest do Mac.
- A numeração começa em 6.0. As HIDE 4.x já estão nos PCs, e o repositório Electron já publicou uma `v5.0.0`.
