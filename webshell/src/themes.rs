//! Thèmes intégrés, utilisables par n'importe quelle app configurée
//! (`"theme": "dolibarr"` dans `apps/<id>.json`, ou `webapp-rs add … --theme dolibarr`).

/// Un thème : une feuille de style « user » et un script du cadre principal.
#[derive(Clone, Copy)]
pub struct Theme {
    pub css: &'static str,
    pub js: &'static str,
}

/// Noms acceptés par `Theme::by_name`.
pub const NAMES: &[&str] = &["dolibarr"];

impl Theme {
    pub fn by_name(name: &str) -> Option<Theme> {
        match name {
            // Dolibarr (thème eldy) en verre sombre neutre : rail de modules,
            // barre de commande Ctrl+K, filtres repliables, aperçu PDF.
            "dolibarr" => {
                Some(Theme { css: include_str!("themes/dolibarr.css"), js: include_str!("themes/dolibarr.js") })
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tous_les_noms_existent() {
        for name in NAMES {
            let t = Theme::by_name(name).unwrap_or_else(|| panic!("thème {name} absent"));
            assert!(!t.css.is_empty() && !t.js.is_empty());
        }
        assert!(Theme::by_name("inconnu").is_none());
    }
}
