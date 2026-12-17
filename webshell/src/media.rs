//! Apps « media » (option `media`) : micro, caméra, partage d'écran et appels WebRTC.
//!
//! WebRTC n'existe que si le WebKitGTK chargé a été compilé avec (`ENABLE_WEB_RTC`, backend
//! libwebrtc) : c'est le cas d'un WebKit compilé à part et désigné par `webkit_dir`. Les appels
//! chiffrés de Discord (DAVE) passent en plus par les transformations de trames
//! (`RTCRtpScriptTransform`), une fonction WebKit marquée « mature » mais coupée par défaut :
//! elle est activée ici par son identifiant, `WebRTCEncodedTransform`.

use std::ffi::{CStr, c_char, c_int, c_void};

use gtk::glib::object::ObjectType;
use webkit2gtk::{SettingsExt, WebViewExt};

use crate::i18n::tr;

/// API « features » de WebKitGTK (2.42 et plus), absente de la crate webkit2gtk 2.0.
mod ffi {
    use super::{c_char, c_int, c_void};

    unsafe extern "C" {
        pub fn webkit_settings_get_all_features() -> *mut c_void;
        pub fn webkit_feature_list_get_length(list: *mut c_void) -> usize;
        pub fn webkit_feature_list_get(list: *mut c_void, index: usize) -> *mut c_void;
        pub fn webkit_feature_list_unref(list: *mut c_void);
        pub fn webkit_feature_get_identifier(feature: *mut c_void) -> *const c_char;
        pub fn webkit_settings_set_feature_enabled(settings: *mut c_void, feature: *mut c_void, enabled: c_int);
    }
}

/// Active une fonction WebKit par son identifiant. Faux si ce WebKit ne la connaît pas.
fn enable_feature(settings: &webkit2gtk::Settings, identifier: &str) -> bool {
    let target = settings.as_ptr() as *mut c_void;
    // SAFETY : appels documentés de l'API C de WebKitGTK ; la liste est libérée une fois lue,
    // et `target` vit tant que `settings`.
    unsafe {
        let list = ffi::webkit_settings_get_all_features();
        if list.is_null() {
            return false;
        }
        let mut found = false;
        for i in 0..ffi::webkit_feature_list_get_length(list) {
            let feature = ffi::webkit_feature_list_get(list, i);
            let id = ffi::webkit_feature_get_identifier(feature);
            if !id.is_null() && CStr::from_ptr(id).to_bytes() == identifier.as_bytes() {
                ffi::webkit_settings_set_feature_enabled(target, feature, 1);
                found = true;
                break;
            }
        }
        ffi::webkit_feature_list_unref(list);
        found
    }
}

/// Réglages WebKit d'une app « media ».
pub fn enable(wk: &webkit2gtk::WebView, app_id: &str) {
    let Some(settings) = WebViewExt::settings(wk) else { return };
    settings.set_enable_webrtc(true);
    settings.set_enable_media_stream(true);
    settings.set_enable_mediasource(true);
    if enable_feature(&settings, "WebRTCEncodedTransform") {
        eprintln!("{app_id}: {}", tr("WebRTC on, with frame transforms", "WebRTC actif, transformations de trames comprises"));
    } else {
        eprintln!(
            "{app_id}: {}",
            tr(
                "this WebKitGTK has no frame transforms: encrypted calls (Discord) will not work",
                "ce WebKitGTK n'a pas les transformations de trames : pas d'appels chiffrés (Discord)"
            )
        );
    }
}
