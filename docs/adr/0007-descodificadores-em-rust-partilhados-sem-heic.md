# Os mesmos descodificadores de imagem em Rust no Windows e no Linux, sem HEIC

No Mac, o ImageIO abre capas em qualquer formato e converte o JPEG para sRGB. No Windows e no Linux, as capas abrem-se com descodificadores em Rust, os mesmos nos dois sistemas, dentro do crate `hide-pc`. Aceitam JPEG, PNG e WebP. Assim, há uma só implementação a provar com as imagens de teste que já servem a HIDE para Mac, como o ADR-0001 previa para uma HIDE fora da Apple. O HEIC é recusado com uma mensagem clara.

## Opções consideradas

- **Os descodificadores de cada sistema**, o WIC no Windows e o GdkPixbuf no Linux. Abrem mais formatos, incluindo HEIC quando a extensão está instalada, mas comportam-se de forma diferente em cada sistema e em cada máquina.
- **A libheif para o HEIC.** É LGPL e podia ser ligada dinamicamente (ADR-0006), mas não vem com o Windows, e no Linux depende da distribuição.

## Consequências

- A conversão para sRGB que o ImageIO faz no Mac tem de ser reproduzida. Uma capa JPEG tem de dar os mesmos píxeis nas três HIDE de secretária, e isso prova-se com as imagens de teste.
- Uma fotografia HEIC de um iPhone tem de ser convertida antes de servir de capa no Windows ou no Linux.
