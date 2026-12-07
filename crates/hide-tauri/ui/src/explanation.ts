// What the person reads when the engine gives no result: for each code of the engine (the HIDE
// web's), the key of the text HIDE para Mac shows (crates/hide-app/src/explanation.rs), which is the
// iPhone's. A key is the Portuguese text, looked up in the catalog with `tr`.

const texts: Record<string, string> = {
  UNSUPPORTED_IMAGE: "Escolha uma imagem PNG ou JPEG.",
  INVALID_IMAGE: "Não foi possível abrir esta imagem. O ficheiro pode estar danificado.",
  IMAGE_TOO_LARGE: "A imagem é demasiado grande. O limite é de 20 MB e de 16 milhões de píxeis.",
  NO_PAYLOAD: "Não foi encontrada nenhuma mensagem nesta imagem.",
  CORRUPT_PAYLOAD:
    "A mensagem desta imagem está danificada. A imagem foi alterada depois de a mensagem ser ocultada.",
  UNVERIFIED_PAYLOAD:
    "Esta mensagem usa um formato antigo, que só se abre na interface histórica da HIDE web.",
  PASSWORD_REQUIRED:
    "Esta imagem está protegida por palavra-passe e só se abre na interface histórica da HIDE web.",
  BINARY_PAYLOAD: "O que está oculto nesta imagem não é uma mensagem de texto.",
  EMPTY_MESSAGE: "Escreva a mensagem a ocultar.",
  CAPACITY_EXCEEDED: "A mensagem não cabe nesta imagem.",
  VERIFICATION_FAILED:
    "Não foi possível conferir a imagem gerada, por isso não foi disponibilizada. Experimente outra imagem.",
  NOT_FOR_YOU:
    "Esta mensagem não é para si: só a identidade a quem foi destinada a consegue extrair. Se criou uma identidade nova neste dispositivo, as mensagens destinadas à anterior já não podem ser extraídas.",
  UNSUPPORTED_VERSION:
    "Esta mensagem destinada foi criada por uma versão mais recente da HIDE. Atualize a app para a extrair.",
  IDENTITY_UNAVAILABLE:
    "Não foi possível ler nem guardar a identidade deste dispositivo. Desbloqueie o dispositivo e tente novamente.",
  INVALID_CODE: "Este código não é válido. Peça à pessoa que o partilhe de novo.",
  NO_QR_CODE: "Não foi encontrado nenhum QR nesta imagem.",
  QR_WITHOUT_CODE: "Este QR não tem um código HIDE. Use o QR de «O meu código», na app ou na HIDE web.",
  DUPLICATE_CONTACT: "Este código já está guardado como contacto.",
  OWN_CODE: "Este é o seu próprio código.",
  NAME_REQUIRED: "Dê um nome a este contacto para o reconhecer mais tarde.",
  UNKNOWN_CONTACT: "Este contacto já não existe.",
  SAME_CODE: "Este já é o código deste contacto.",
  STORAGE_UNAVAILABLE: "Não foi possível ler nem guardar os contactos neste dispositivo.",
  // hide-pc's own: the PC does not open HEIC (ADR-0007).
  HEIC_UNSUPPORTED:
    "Esta imagem é HEIC, um formato que a HIDE não abre neste computador. Converta-a para JPEG ou PNG e escolha-a de novo.",
};

/**
 * The HIDE 4.x of the PC wrote images that this HIDE does not read (ADR-0009): to the engine they
 * carry no message.
 */
const olderVersion =
  "As imagens feitas pela HIDE 4.x só se abrem na versão anterior, que está em hideapp.uk/download.";

/**
 * The app's own code for an addressed message, hidden or extracted, on a Linux with no Secret
 * Service, where no identity can be kept (ADR-0008): what «O meu código» says there.
 */
const noSecretService = [
  "Este PC não tem um Secret Service, o cofre do Linux onde a HIDE guarda a identidade, por isso não é possível criar uma. A HIDE nunca guarda a identidade num ficheiro.",
  "Para criar uma identidade, instale o gnome-keyring, ou ligue o Secret Service do KWallet, e volte a entrar no PC. Até lá, pode ocultar e extrair mensagens abertas.",
];

/** Why the contacts refused a change: the engine's code, and the name a code is saved under. */
export interface Refusal {
  code: string;
  savedAs: string | null;
}

/**
 * What is wrong with a code offered to the contacts, as the key of its text and the arguments of
 * it: the Mac's explanation, with the name a code already saved has.
 */
export function refusal({ code, savedAs }: Refusal): [string, ...string[]] {
  if (code === "DUPLICATE_CONTACT" && savedAs !== null) {
    return ["Este código já está guardado como «%@».", savedAs];
  }
  return [explanation(code)[0]!];
}

/**
 * The keys of the paragraphs that explain `code`, the first the Mac's. A code the engine does not
 * have, as for a file that could not be read, says that the image did not open.
 */
export function explanation(code: string): string[] {
  if (code === "NO_SECRET_SERVICE") return noSecretService;
  const text = texts[code] ?? texts.INVALID_IMAGE;
  return code === "NO_PAYLOAD" ? [text, olderVersion] : [text];
}
