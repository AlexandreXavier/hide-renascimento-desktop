# O mesmo registo da App Store que a HIDE para iPhone e iPad

A HIDE para Mac usa o bundle ID `uk.hideapp.hide` e é publicada como a plataforma macOS do mesmo registo do App Store Connect. Com essa compra universal, quem comprou a HIDE no iPhone tem-na no Mac, pelo mesmo preço. Assim reaproveita o nome, a etiqueta de privacidade, a disponibilidade, o processo de publicação e o ficheiro de associação publicado em `app.hideapp.uk`, que já indica este app ID e por isso abre as ligações de contacto também no Mac.

## Opções consideradas

- **Uma app separada, com preço próprio.** Trazia receita do Mac, mas obrigava a uma página, um bundle ID e uma entrada no ficheiro de associação novos.
- **Fora da loja**, um DMG assinado com Developer ID e vendido pelo site. Evitava a revisão da Apple, mas obrigava a cobrar, distribuir e atualizar por conta própria.

## Consequências

- Nos Mac Apple silicon, a HIDE para Mac ocupa o lugar da versão de iPad. Para que quem usou a versão de iPad nesse Mac mantenha a identidade e os contactos, a HIDE para Mac usa os mesmos nomes:
  - o item de Keychain `uk.hideapp.hide.identidade` / `v1`, no grupo `635BWCCT3R.uk.hideapp.hide`;
  - o `contactos.json` no grupo `group.uk.hideapp.hide`.

  Falta confirmar que o macOS 12 a 14 aceita um grupo com o prefixo `group.`. Se não aceitar, perde-se só esta continuidade.
- O nome e o subtítulo são os mesmos nas duas plataformas. A descrição, as palavras-chave, as capturas e o suporte (`https://www.hideapp.uk/support/mac`) são próprios do Mac. A política de privacidade é uma só para o registo, por isso a página `/privacy/ios` passa a cobrir também o Mac, sem mudar de endereço.
- A versão do Mac começa em 1.0 e avança separada da versão do iPhone.
- Mudar o bundle ID mais tarde faria perder a compra universal e a continuidade.
