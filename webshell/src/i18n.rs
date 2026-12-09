//! Messages en deux langues : français si la locale est française, anglais sinon.

use std::sync::OnceLock;

fn is_french(lang: Option<&str>) -> bool {
    lang.is_some_and(|v| v.to_ascii_lowercase().starts_with("fr"))
}

/// Vrai si `LC_ALL`, `LC_MESSAGES` ou `LANG` (dans cet ordre) désigne le français.
pub fn french() -> bool {
    static FR: OnceLock<bool> = OnceLock::new();
    *FR.get_or_init(|| {
        let lang =
            ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty()));
        is_french(lang.as_deref())
    })
}

/// Choisit la version anglaise ou française d'un message.
pub fn tr<'a>(en: &'a str, fr: &'a str) -> &'a str {
    if french() { fr } else { en }
}

#[cfg(test)]
mod tests {
    use super::is_french;

    #[test]
    fn locale_francaise_reconnue() {
        assert!(is_french(Some("fr_FR.UTF-8")));
        assert!(is_french(Some("FR")));
        assert!(!is_french(Some("en_US.UTF-8")));
        assert!(!is_french(Some("C")));
        assert!(!is_french(None));
    }
}
