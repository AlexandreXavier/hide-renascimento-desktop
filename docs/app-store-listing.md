# Mac App Store listing

The texts of the Mac App Store product page of HIDE for Mac, in the languages of the app. They use the approved words of `GLOSSARY.md`, and Spanish uses «tú». Every claim here is something the app does in V1; change the text when the app changes. `crates/hide-app/tests/listing.rs` holds the limits and the shared fields, and `crates/hide-app/tests/glossary.rs` the words.

HIDE for Mac is the macOS platform of the same App Store Connect record as HIDE for iPhone and iPad, with the same bundle ID (ADR-0002): its name, subtitle, price, availability, privacy label and answers about encryption are the record's, which the iPhone's listing (`docs/app-store-listing.md` in the iPhone's repository) states. The description, the keywords, the promotional text, the screenshots and the support URL are the Mac's own.

Limits: name and subtitle 30 characters, promotional text 170, keywords 100, description 4000.

## Shared by every language

| Field | Value |
| --- | --- |
| Primary language | English (U.K.) |
| Bundle ID | `uk.hideapp.hide` |
| SKU | `hideapp-ios-v1` (the record's: the Mac has none of its own) |
| Price | 2,99 € (Portugal as the base country), the same purchase as HIDE for iPhone and iPad |
| Availability | The record's: every country or region except France and mainland China |
| Primary category | Utilities |
| Age rating | 4+, every question answered «None» or «No» |
| Copyright | 2026 José Alexandre Almeida Xavier |
| Privacy label | Data Not Collected |
| Encryption | Standard algorithms in addition to macOS (secp256k1 through libsecp256k1, ChaCha20, HMAC-SHA256); not sold in France, so no export documentation is required. The project does not declare `ITSAppUsesNonExemptEncryption`: with `YES` and no export compliance code, App Store Connect refuses the upload. The answer is given for each build in App Store Connect. |
| Minimum macOS | 12.0 |
| Architectures | Apple silicon and Intel (universal) |
| Marketing URL | https://www.hideapp.uk |
| Support URL | https://www.hideapp.uk/support/mac |
| Privacy policy URL | https://www.hideapp.uk/privacy/ios |
| Screenshots | Mac, 2880 × 1800: Hide, Reveal and Contacts, made by `scripts/screenshots/make.sh` |

The Mac asks for no network, camera or Photos permission (ADR-0005), which is what the privacy label «Data Not Collected» rests on. The privacy policy is one for the record: `/privacy/ios` also covers the Mac, without changing its address.

The Portuguese name «HIDE-Mensagens em Imagens» belongs to the July app (`com.hide.apple.native`), which is still for sale. Until it is withdrawn or renamed, the Portuguese name and subtitle cannot go on this record's page; the other Portuguese texts can, and are below.

## English (U.K.)

**Name:** HIDE-Messages in Images

**Subtitle:** Text hidden in your photos

**Promotional text:**

Hide a message in a photo on your Mac and send it like any other photo. An addressed message can only be revealed on your contact's device. Nothing collected.

**Keywords:** steganography,secret,hidden,photo,picture,conceal,text,code,qr,cover,privacy,drag,mac

**Description:**

Hide a message inside a photo. The photo looks the same, and you send it like any other photo.

TWO KINDS OF MESSAGE
• Open message: anyone with the image and HIDE can reveal it.
• Addressed message: only your contact's device can reveal it.

HOW IT WORKS
1. Choose a cover image with ⌘O, or drag one into the window from Finder or the Photos app. Paste one with ⌘V if you have copied it. Any format macOS opens will do, HEIC included.
2. Write the message and choose who it is for.
3. Drag the image out of the window into WhatsApp for Mac, Mail or Finder. Or use the Share menu, save it as a PNG, or copy it.

To reveal a message, drag the image from your conversation into HIDE, drop it on the HIDE icon in the Dock, choose Open With → HIDE in Finder, or paste it. HIDE reads the file itself, so the message is not lost on the way.

CONTACTS
Save a contact by pasting the link or the code they shared with you, or by reading the QR in an image: a file, an image you drag in or paste, or a screenshot. A contact link opened in Safari, Mail or WhatsApp brings you straight to HIDE. Compare a 30-digit number with them to mark the contact as verified.

YOUR IDENTITY BELONGS TO THIS MAC
To receive addressed messages, you create an identity. It belongs to this Mac: it does not go to iCloud, it does not move to another Mac, to your iPhone or to HIDE web, and it has no backup. Each person who has their own login on the Mac has their own identity and contacts. If you change Macs, you create a new identity and share the new code.

NOTHING COLLECTED
HIDE never connects to the internet. No sign-up, no analytics, no ads. It asks for no access to the camera or to your photo library.

WORKS WITH HIDE WEB, IPHONE AND IPAD
An image hidden on the Mac can be revealed in HIDE web, free in the browser, and in HIDE for iPhone and iPad, and the other way round. If you bought HIDE for iPhone and iPad, HIDE for Mac is included: you do not pay again.

GOOD TO KNOW
Send the image as a photo. The message survives sending, but it is lost if the image is cropped, edited or resized.

In English, Portuguese and Spanish, for Macs with Apple silicon or Intel, on macOS 12 or later.

## Español (España)

**Name:** HIDE-Mensajes en Imágenes

**Subtitle:** Texto oculto en tus fotos

**Promotional text:**

Oculta un mensaje en una foto en tu Mac y envíala como cualquier otra. Dirígelo a un contacto y solo su dispositivo podrá extraerlo. No se recoge ningún dato.

**Keywords:** esteganografía,secreto,oculto,foto,fotografía,ocultar,texto,código,qr,cobertura,privacidad,mac

**Description:**

Oculta un mensaje dentro de una foto. La foto se ve igual y la envías como cualquier otra.

DOS TIPOS DE MENSAJE
• Mensaje abierto: cualquier persona con la imagen y HIDE puede extraerlo.
• Mensaje dirigido: solo el dispositivo de tu contacto puede extraerlo.

CÓMO FUNCIONA
1. Elige una imagen de cobertura con ⌘O, o arrastra una a la ventana desde el Finder o la app Fotos. Pega una con ⌘V si la has copiado. Sirve cualquier formato que macOS abra, HEIC incluido.
2. Escribe el mensaje y elige para quién es.
3. Arrastra la imagen fuera de la ventana hasta WhatsApp para Mac, Mail o el Finder. O usa el menú Compartir, guárdala como PNG o cópiala.

Para extraer un mensaje, arrastra la imagen de tu conversación a HIDE, suéltala sobre el icono de HIDE en el Dock, elige Abrir con → HIDE en el Finder, o pégala. HIDE lee el propio archivo, así que el mensaje no se pierde por el camino.

CONTACTOS
Guarda un contacto pegando el enlace o el código que compartió contigo, o leyendo el QR de una imagen: un archivo, una imagen que arrastres o pegues, o una captura de pantalla. Un enlace de contacto abierto en Safari, Mail o WhatsApp te lleva directamente a HIDE. Compara con esa persona un número de 30 dígitos para marcar el contacto como verificado.

TU IDENTIDAD PERTENECE A ESTE MAC
Para recibir mensajes dirigidos, creas una identidad, que pertenece a este Mac: no va a iCloud, no pasa a otro Mac, a tu iPhone ni a HIDE web, y no tiene copia de seguridad. Cada persona con su propio inicio de sesión en el Mac tiene su propia identidad y sus propios contactos. Si cambias de Mac, creas una identidad nueva y compartes el nuevo código.

NO SE RECOGE NINGÚN DATO
HIDE nunca se conecta a internet. Sin registro, sin análisis, sin anuncios. No pide acceso a la cámara ni a tu fototeca.

FUNCIONA CON HIDE WEB, IPHONE Y IPAD
Una imagen ocultada en el Mac se puede extraer en HIDE web, gratis en el navegador, y en HIDE para iPhone y iPad, y al revés. Si compraste HIDE para iPhone y iPad, HIDE para Mac está incluida: no vuelves a pagar.

CONVIENE SABER
Envía la imagen como foto. El mensaje resiste el envío, pero se pierde si la imagen se recorta, se edita o se redimensiona.

En inglés, portugués y español, para Mac con Apple silicon o Intel, en macOS 12 o posterior.

## Português (Portugal)

Name and subtitle are the record's: the Portuguese name «HIDE-Mensagens em Imagens» still belongs to the July app, so this section sets neither. It speaks to the person as «você» (the third person: «Oculte», «escolha»), like the iPhone's page, and uses the glossary's words (Ocultar, Extrair, mensagem destinada, imagem de cobertura). It was put in App Store Connect on 2026-12-03, before the first submission, with the support URL `/support/mac`.

**Promotional text:**

Oculte uma mensagem numa fotografia no Mac e envie-a como qualquer outra. Destinada a um contacto, só o dispositivo dele a pode extrair. Nada é recolhido.

**Keywords:** esteganografia,segredo,oculto,escondido,fotografia,imagem,texto,código,qr,privacidade,mensagem,mac

**Description:**

Oculte uma mensagem dentro de uma fotografia. A fotografia fica igual e envia-a como qualquer outra fotografia.

DOIS TIPOS DE MENSAGEM
• Mensagem aberta: qualquer pessoa com a imagem e a HIDE a pode extrair.
• Mensagem destinada: só o dispositivo do seu contacto a pode extrair.

COMO FUNCIONA
1. Escolha uma imagem de cobertura com ⌘O, ou arraste uma para a janela a partir do Finder ou da app Fotografias. Cole uma com ⌘V, se a tiver copiado. Serve qualquer formato que o macOS abra, HEIC incluído.
2. Escreva a mensagem e escolha a quem se destina.
3. Arraste a imagem para fora da janela, para o WhatsApp para Mac, o Mail ou o Finder. Ou use o menu Partilhar, guarde-a como PNG ou copie-a.

Para extrair uma mensagem, arraste a imagem da sua conversa para a HIDE, largue-a sobre o ícone da HIDE no Dock, escolha Abrir com → HIDE no Finder, ou cole-a. A HIDE lê o próprio ficheiro, por isso a mensagem não se perde pelo caminho.

CONTACTOS
Guarde um contacto colando a ligação ou o código que essa pessoa partilhou consigo, ou lendo o QR de uma imagem: um ficheiro, uma imagem que arraste ou cole, ou uma captura de ecrã. Uma ligação de contacto aberta no Safari, no Mail ou no WhatsApp leva-o diretamente à HIDE. Compare com essa pessoa um número de 30 algarismos para marcar o contacto como verificado.

A SUA IDENTIDADE PERTENCE A ESTE MAC
Para receber mensagens destinadas, cria uma identidade. Ela pertence a este Mac: não vai para o iCloud, não passa para outro Mac, para o iPhone nem para a HIDE web, e não tem cópia de segurança. Cada pessoa com o seu próprio início de sessão no Mac tem a sua identidade e os seus contactos. Se mudar de Mac, cria uma nova identidade e partilha o novo código.

NADA É RECOLHIDO
A HIDE nunca se liga à internet. Sem registo, sem análises, sem anúncios. Não pede acesso à câmara nem à fototeca.

FUNCIONA COM A HIDE WEB, O IPHONE E O IPAD
Uma imagem ocultada no Mac pode ser extraída na HIDE web, gratuita no navegador, e na HIDE para iPhone e iPad, e vice-versa. Se comprou a HIDE para iPhone e iPad, a HIDE para Mac está incluída: não paga outra vez.

BOM SABER
Envie a imagem como fotografia. A mensagem resiste ao envio, mas perde-se se a imagem for recortada, editada ou redimensionada.

Em inglês, português e espanhol, para Macs com Apple silicon ou Intel, no macOS 12 ou posterior.
