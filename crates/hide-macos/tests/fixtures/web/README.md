# Fixtures de compatibilidade com a HIDE web

Imagens de cobertura escritas pela HIDE web, com o que cada uma tem de devolver ao extrair. Servem para provar que a HIDE para iPhone e iPad lê o que a web escreve. Nenhuma mensagem foi ocultada por código deste repositório: o gerador só chama o motor e o módulo de mensagens de uma cópia da HIDE web. Em dois casos mexe na imagem depois de a web a escrever, para a rodar ou para a estragar.

## Imagens

| Ficheiro | O que prova |
| --- | --- |
| `aberta.png` | Mensagem aberta, com acentos, um emoji e duas linhas. |
| `aberta-capacidade-cheia.png` | Mensagem aberta que ocupa todos os bytes disponíveis na imagem. |
| `aberta-reduzida.png` | Imagem de cobertura de 2000 × 750 px, que a web reduziu para 1280 × 480 px antes de ocultar. |
| `aberta-lados-nao-multiplos-de-8.png` | Imagem de 333 × 251 px: os píxeis que sobram dos blocos de 8 × 8 não contam. |
| `aberta-recomprimida.jpg` | Mensagem aberta depois de a imagem ser recomprimida em JPEG (qualidade 75, 4:2:0) com a mesma dimensão, como faz o transporte. |
| `aberta-orientacao-exif.jpg` | JPEG guardado de lado (480 × 640 px) com a orientação EXIF 6, como escreve a câmara de um telemóvel. A mensagem está na imagem tal como é vista, 640 × 480 px. |
| `aberta-alterada.png` | Imagem em que uma faixa foi repintada depois de a mensagem ser ocultada: a integridade falha. |
| `destinada.png` | Mensagem destinada, do remetente de ensaio para o destinatário de ensaio. |
| `aberta-dct-v1.png` | Fixture dos testes da HIDE web: mensagem aberta escrita antes de existirem mensagens destinadas. |
| `palavra-passe-dct-v1.png` | Fixture dos testes da HIDE web: mensagem protegida por palavra-passe, que a app não lê. |
| `sem-mensagem.png` | Imagem sem mensagem. |

## Índice

`index.json` é o que os testes leem:

- `source` — o commit da HIDE web que gerou o conjunto.
- `testIdentities` — as três identidades de ensaio (`remetente`, `destinatario`, `terceira`), com chave privada, chave pública e código.
- `verifications` — o número da verificação que a web mostra a cada par dessas identidades.
- `images` — a dimensão de cada imagem e quantos bytes de texto a web diz caberem numa imagem de cobertura dessa dimensão, numa mensagem aberta (`openCapacity`) e numa destinada (`destinedCapacity`).
- `cases` — o que se espera ao extrair. `reader` é a identidade que extrai (`null` quando o dispositivo não tem identidade). Um caso tem `kind`, `text` e `textBytes`, e `sender` quando a mensagem é destinada; ou então tem `error`. A mesma imagem pode ter vários casos: `destinada.png` é lida pelo destinatário, por uma terceira identidade e sem identidade.

Os valores de `error` são os códigos da HIDE web. `PASSWORD_REQUIRED` é o que a web responde sem a palavra-passe; a app não lê estas imagens e explica-o em vez de a pedir.

## Chaves de ensaio

As chaves privadas em `testIdentities` estão escritas à vista e derivam do próprio nome (`SHA-256("HIDE chave de ensaio: remetente")`, e o mesmo para as outras). Servem só para os testes: nunca são usadas numa identidade verdadeira nem fora desta pasta.

## Voltar a gerar

É preciso uma cópia da HIDE web com as dependências dos seus testes instaladas, incluindo o Pillow, e sem alterações por gravar. A partir da raiz deste repositório:

```sh
node scripts/web-fixtures.mjs ../hide-web
```

O gerador confere cada caso com a HIDE web antes de escrever (no JPEG com orientação EXIF, sobre a imagem que o Pillow endireita, porque fora do browser a web não abre JPEG) e só depois substitui as imagens e o índice. Os valores aleatórios da mensagem destinada são fixos, por isso o mesmo commit da web, com as mesmas versões do Node e do Pillow, escreve ficheiros iguais byte a byte. Com outras versões os bytes podem mudar; o conteúdo esperado não.
