# Sem rede e sem câmara

A HIDE para Mac pede à sandbox apenas os ficheiros escolhidos pela pessoa, o grupo da app, o grupo de Keychain e os domínios associados. Não pede rede, câmara nem fototeca. Sem rede, a etiqueta de privacidade «Data Not Collected» pode ser verificada pelos entitlements da app.

Sem câmara, o QR de um contacto é lido numa imagem: um ficheiro, uma imagem arrastada ou colada, ou uma captura de ecrã. A imagem de cobertura vem de um ficheiro, de arrastar (também a partir da app Fotografias) ou de colar.

## Opções consideradas

- **Ler o QR pela câmara do Mac.** A câmara está mal colocada para apontar a um telemóvel, e usar o iPhone como câmara (Continuity Camera) exige o macOS 13.
- **Escolher a capa na fototeca.** O seletor de Fotografias só existe a partir do macOS 13, e o acesso a toda a fototeca pedia uma autorização para algo que arrastar já resolve.

## Consequências

- Nada na app consegue receber ou enviar dados pela rede. As ligações para o suporte e para a HIDE web abrem no browser.
- Acrescentar a rede ou a câmara mais tarde muda os entitlements e pode mudar a etiqueta de privacidade. Exige rever este ADR.
