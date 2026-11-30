//! What the person reads when the engine gives no result: the iPhone's text for each error
//! (HIDEShared/ErrorText.swift), from the same catalog.

use hide_core::HideError;
use objc2::rc::Retained;
use objc2_foundation::NSString;

use crate::text::tr;

pub(crate) fn explanation(error: HideError) -> Retained<NSString> {
    match error {
        HideError::UnsupportedImage => tr("Escolha uma imagem PNG ou JPEG."),
        HideError::InvalidImage => {
            tr("Não foi possível abrir esta imagem. O ficheiro pode estar danificado.")
        }
        HideError::ImageTooLarge => {
            tr("A imagem é demasiado grande. O limite é de 20 MB e de 16 milhões de píxeis.")
        }
        HideError::NoPayload => tr("Não foi encontrada nenhuma mensagem nesta imagem."),
        HideError::CorruptPayload => tr(
            "A mensagem desta imagem está danificada. A imagem foi alterada depois de a mensagem ser ocultada.",
        ),
        HideError::UnverifiedPayload => tr(
            "Esta mensagem usa um formato antigo, que só se abre na interface histórica da HIDE web.",
        ),
        HideError::PasswordRequired => tr(
            "Esta imagem está protegida por palavra-passe e só se abre na interface histórica da HIDE web.",
        ),
        HideError::BinaryPayload => {
            tr("O que está oculto nesta imagem não é uma mensagem de texto.")
        }
        HideError::EmptyMessage => tr("Escreva a mensagem a ocultar."),
        HideError::CapacityExceeded => tr("A mensagem não cabe nesta imagem."),
        HideError::VerificationFailed => tr(
            "Não foi possível conferir a imagem gerada, por isso não foi disponibilizada. Experimente outra imagem.",
        ),
        HideError::NotForYou => tr(
            "Esta mensagem não é para si: só a identidade a quem foi destinada a consegue extrair. Se criou uma identidade nova neste dispositivo, as mensagens destinadas à anterior já não podem ser extraídas.",
        ),
        HideError::IdentityUnavailable => tr(
            "Não foi possível ler nem guardar a identidade deste dispositivo. Desbloqueie o dispositivo e tente novamente.",
        ),
    }
}
