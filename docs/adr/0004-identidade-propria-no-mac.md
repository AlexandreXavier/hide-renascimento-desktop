# Uma identidade própria em cada Mac

O Mac é outro dispositivo, por isso tem a sua própria identidade. Fica no Keychain do Mac, só neste dispositivo, sem iCloud, sem cópias de segurança e sem exportação, tal como o ADR-0002 da HIDE para iPhone e iPad define para o iPhone. É assim mesmo com a compra universal e com o mesmo Apple ID nos dois aparelhos.

## Opções consideradas

- **Sincronizar a identidade entre o iPhone e o Mac pelo iCloud Keychain.** Evitava ter dois códigos, mas punha a chave secreta num serviço de terceiros e quebrava a regra que todas as HIDE seguem.

## Consequências

- Quem usa a HIDE no iPhone e no Mac tem dois códigos. Quem lhe destina uma mensagem escolhe para que dispositivo a destina, e uma mensagem destinada ao iPhone não pode ser extraída no Mac.
- Cada conta de utilizador do macOS tem a sua identidade.
- A única identidade partilhada é a do mesmo Mac Apple silicon onde foi usada a versão de iPad (ADR-0002), porque continua a ser o mesmo dispositivo.
