# Sem rede nem verificação de licença em Windows e Linux, e a HIDE 4.x como versão anterior

A HIDE para Windows e a HIDE para Linux seguem o ADR-0005: não têm código de rede, não usam câmara e não se atualizam sozinhas. A webview só carrega a própria app. A compra é verificada apenas no /download do site, por isso quem receber o instalador de outra pessoa consegue usá-lo, como já acontece com o APK de Android. As atualizações descarregam-se de novo do /download.

As HIDE 4.x continuam no /download como «versão anterior». A HIDE nova não lê as imagens que elas fazem, que usam Spread-Spectrum, F5 e o envelope V6 do repositório `hide-whatsapp-nostr`, e não importa as suas identidades. Não instala nem desinstala nada da 4.x, e as duas podem coexistir no mesmo PC.

## Opções consideradas

- **Uma verificação de licença na app.** Obrigava a ter rede e a mexer nas garantias de privacidade.
- **Portar para o `hide-core` a leitura das imagens 4.x.** Esse código é AGPL e não pode entrar no motor.
- **Retirar a 4.x.** Quem tem imagens antigas deixava de as conseguir abrir.

## Consequências

- O site precisa de uma tarefa própria no `hide-site`: cartões de Windows e Linux para a HIDE nova, a 4.x passada para «versão anterior» com uma frase sobre a incompatibilidade, e a política de privacidade alargada a Windows e Linux.
- Os instaladores são compilados e assinados em GitHub Actions e enviados por script para o Vercel Blob, de onde o /download os serve.
