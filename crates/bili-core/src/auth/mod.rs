// Ported from jay3-yy/BiliPai (WbiUtils.kt, WbiKeyManager.kt, AppSignUtils.kt, LoginCookieImportPolicy.kt, SessionRepository.kt, LoginViewModel.kt, TokenRefreshHelper.kt)
// Licensed under GNU General Public License v3.0 (GPL-3.0).

pub mod app_sign;
pub mod cookie_import;
pub mod login;
pub mod phone_region;
pub mod qr_matrix;
pub mod rsa_pkcs1;
pub mod transfer;
pub mod wbi;

pub use app_sign::{sign_encoded, sign_raw, AppCredential};
pub use cookie_import::parse_login_cookie_header;
pub use login::{
    AuthService, CaptchaChallenge, LoginMethod, OfficialQrAuthorizationResult, OfficialQrTarget,
    PasswordLoginOutcome, PasswordRsaKey, QrCodeChallenge, QrPollState, SafeCenterInfo,
    SafeCenterRiskChallenge, SmsLoginOutcome, UserCaptchaCompletion,
};
pub use phone_region::{parse_country_list, PhoneRegion};
pub use qr_matrix::{QrEcLevel, QrMatrix};
pub use rsa_pkcs1::{modpow_bytes, pkcs1v15_pad, RsaPublicKey};
pub use transfer::{
    export_transfer_qr_payload, import_transfer_qr_payload, TransferPayload, TransferSession,
    DEFAULT_TRANSFER_TTL_MS, TRANSFER_PAYLOAD_VERSION, TRANSFER_SCHEME_PREFIX,
};
pub use wbi::{
    extract_key_stem, gen_web_ticket_hexsign, mixin_key, wbi_sign, WbiKeyManager, WbiKeys,
    WbiSignOptions, MIXIN_KEY_ENC_TAB,
};
