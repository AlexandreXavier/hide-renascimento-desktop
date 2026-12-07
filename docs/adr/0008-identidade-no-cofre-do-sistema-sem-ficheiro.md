# A identidade no cofre do sistema, nunca num ficheiro

A identidade é guardada no Gestor de Credenciais do Windows, protegido pelo DPAPI. No Linux vai para o Secret Service, que é o GNOME Keyring ou o KWallet. Os contactos ficam num `contactos.json` na pasta de dados da pessoa (`%APPDATA%` ou `~/.local/share`), no mesmo formato do Mac.

Num Linux sem Secret Service, a HIDE continua a ocultar e extrair mensagens abertas. Não cria identidade e explica porquê, em vez de guardar a chave privada num ficheiro desprotegido.

## Opções consideradas

- **Recorrer a um ficheiro com permissões 0600 quando falta o Secret Service.** Qualquer programa da mesma pessoa leria a chave, e quem a usasse não saberia que a sua identidade estava menos protegida do que no Mac ou no iPhone.

## Consequências

- Há gestores de janelas mínimos onde não se podem receber mensagens destinadas, até a pessoa instalar um Secret Service.
