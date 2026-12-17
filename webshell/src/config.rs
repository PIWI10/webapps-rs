//! Apps décrites par un fichier de configuration, sans écrire de Rust :
//! `~/.config/webapps-rs/apps/<id>.json`. C'est ce que lit le binaire générique
//! `webapp-rs` (et `dolibarr-rs`, dont l'adresse dépend de chaque installation).
//!
//! ```json
//! {
//!   "name": "Excalidraw",
//!   "url": "https://excalidraw.com/",
//!   "hosts": ["excalidraw.com"],
//!   "search": "https://example.org/search?q={q}",
//!   "tray": false,
//!   "theme": "dolibarr"
//! }
//! ```
//! Seuls `name` et `url` sont obligatoires.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::AppSpec;
use crate::themes::Theme;

/// Identifiants des apps livrées avec leur propre binaire (`<id>-rs`) : ils ne
/// peuvent pas être repris par une app ajoutée (même profil, même nom de bus).
pub const PRESET_IDS: &[&str] = &["github", "reddit", "ft", "audible", "bestgh"];

const DEFAULT_SIZE: (f64, f64) = (1200.0, 850.0);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppConfig {
    /// Identifiant court : c'est le nom du fichier, il n'est pas écrit dedans.
    #[serde(skip)]
    pub id: String,
    /// Nom affiché (titre, notifications, lanceur).
    pub name: String,
    /// Page d'accueil (http ou https).
    pub url: String,
    /// Domaines gardés dans l'app (suffixes). Vide = le domaine de `url`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub hosts: Vec<String>,
    /// Domaines dont la session est reprise du navigateur. Vide = `hosts`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cookie_domains: Vec<String>,
    /// Recherche sur le site : « {q} » est remplacé par la requête encodée.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub search: Option<String>,
    /// Icône dans la barre système ; fermer la fenêtre la masque sans quitter.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub tray: bool,
    /// Micro, caméra, partage d'écran et appels WebRTC (voir `AppSpec::media`).
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub media: bool,
    /// Dossier `lib` d'un autre WebKitGTK pour cette app (voir `AppSpec::webkit_dir`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub webkit_dir: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_agent: Option<String>,
    pub width: f64,
    pub height: f64,
    /// Thème intégré (voir `themes::NAMES`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
}

impl Default for AppConfig {
    fn default() -> Self {
        AppConfig {
            id: String::new(),
            name: String::new(),
            url: String::new(),
            hosts: Vec::new(),
            cookie_domains: Vec::new(),
            search: None,
            tray: false,
            media: false,
            webkit_dir: None,
            user_agent: None,
            width: DEFAULT_SIZE.0,
            height: DEFAULT_SIZE.1,
            theme: None,
        }
    }
}

/// `~/.config/webapps-rs`
pub fn config_root() -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("webapps-rs")
}

/// `~/.local/share/webapps-rs`
pub fn data_root() -> PathBuf {
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("webapps-rs")
}

pub fn apps_dir() -> PathBuf {
    config_root().join("apps")
}

pub fn path(id: &str) -> PathBuf {
    apps_dir().join(format!("{id}.json"))
}

/// Un identifiant : minuscules, chiffres et tirets, 32 caractères au plus,
/// commençant par une lettre ou un chiffre.
pub fn valid_id(id: &str) -> bool {
    let mut chars = id.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_lowercase() || c.is_ascii_digit())
        && id.len() <= 32
        && !id.ends_with('-')
        && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// « Mon ERP (prod) » → « mon-erp-prod ».
pub fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.truncate(32);
    out.trim_matches('-').to_string()
}

/// Hôte d'une URL http(s), en minuscules.
pub fn host_of(url: &str) -> Option<String> {
    let uri = url.parse::<wry::http::Uri>().ok()?;
    matches!(uri.scheme_str(), Some("http" | "https")).then_some(())?;
    uri.host().map(|h| h.to_ascii_lowercase()).filter(|h| !h.is_empty())
}

/// Domaine gardé dans l'app par défaut : l'hôte sans « www. », pour que les
/// sous-domaines du site restent dans la fenêtre.
pub fn default_host(url: &str) -> Option<String> {
    host_of(url).map(|h| h.strip_prefix("www.").unwrap_or(&h).to_string())
}

/// Nom par défaut tiré de l'hôte : « www.notion.so » → « Notion »,
/// « app.example.co.uk » → « Example ».
pub fn default_name(host: &str) -> String {
    const SECOND_LEVEL: &[&str] = &["co", "com", "org", "net", "gouv", "gov", "ac", "edu"];
    let labels: Vec<&str> = host.split('.').filter(|l| !l.is_empty()).collect();
    let label = match labels.len() {
        0 => "",
        1 => labels[0],
        n if n >= 3 && SECOND_LEVEL.contains(&labels[n - 2]) => labels[n - 3],
        n => labels[n - 2],
    };
    let mut chars = label.chars();
    match chars.next() {
        Some(c) => c.to_ascii_uppercase().to_string() + chars.as_str(),
        None => "Web app".to_string(),
    }
}

/// Nom de bus D-Bus d'une app : « mon-erp » → « fr.piwi.webapps.MonErp ».
pub fn bus_name(id: &str) -> String {
    let mut camel = String::new();
    for part in id.split('-').filter(|p| !p.is_empty()) {
        let mut chars = part.chars();
        if let Some(c) = chars.next() {
            camel.push(c.to_ascii_uppercase());
            camel.push_str(chars.as_str());
        }
    }
    if camel.chars().next().is_none_or(|c| c.is_ascii_digit()) {
        camel.insert_str(0, "App");
    }
    format!("fr.piwi.webapps.{camel}")
}

impl AppConfig {
    /// Config minimale pour une URL : nom et identifiant tirés de l'hôte.
    pub fn for_url(url: &str) -> anyhow::Result<AppConfig> {
        let host = default_host(url).ok_or_else(|| anyhow::anyhow!("not an http(s) URL: {url}"))?;
        let name = default_name(&host);
        Ok(AppConfig { id: slug(&name), name, url: url.to_string(), ..Default::default() })
    }

    pub fn effective_hosts(&self) -> Vec<String> {
        if self.hosts.is_empty() { default_host(&self.url).into_iter().collect() } else { self.hosts.clone() }
    }

    pub fn effective_cookie_domains(&self) -> Vec<String> {
        if self.cookie_domains.is_empty() { self.effective_hosts() } else { self.cookie_domains.clone() }
    }

    pub fn validate(&self) -> anyhow::Result<()> {
        if !valid_id(&self.id) {
            anyhow::bail!("invalid id \"{}\" (lowercase letters, digits and dashes, 32 characters at most)", self.id);
        }
        if self.name.trim().is_empty() {
            anyhow::bail!("{}: \"name\" is empty", self.id);
        }
        if host_of(&self.url).is_none() {
            anyhow::bail!("{}: \"url\" must be an http(s) URL, got \"{}\"", self.id, self.url);
        }
        if let Some(search) = &self.search
            && (!search.contains("{q}") || host_of(search).is_none())
        {
            anyhow::bail!("{}: \"search\" must be an http(s) URL containing {{q}}", self.id);
        }
        if let Some(theme) = &self.theme
            && Theme::by_name(theme).is_none()
        {
            anyhow::bail!("{}: unknown theme \"{theme}\" (available: {})", self.id, crate::themes::NAMES.join(", "));
        }
        Ok(())
    }

    /// Lit `apps/<id>.json`. `Ok(None)` si le fichier n'existe pas.
    pub fn load(id: &str) -> anyhow::Result<Option<AppConfig>> {
        let file = path(id);
        let text = match std::fs::read_to_string(&file) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => anyhow::bail!("{}: {e}", file.display()),
        };
        let cfg = Self::parse(id, &text).map_err(|e| anyhow::anyhow!("{}: {e}", file.display()))?;
        Ok(Some(cfg))
    }

    pub fn parse(id: &str, json: &str) -> anyhow::Result<AppConfig> {
        let mut cfg: AppConfig = serde_json::from_str(json)?;
        cfg.id = id.to_string();
        cfg.validate()?;
        Ok(cfg)
    }

    pub fn save(&self) -> anyhow::Result<PathBuf> {
        self.validate()?;
        let file = path(&self.id);
        std::fs::create_dir_all(apps_dir())?;
        let tmp = file.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_string_pretty(self)? + "\n")?;
        std::fs::rename(&tmp, &file)?;
        Ok(file)
    }

    /// Toutes les apps configurées, triées par identifiant ; les fichiers
    /// illisibles sont ignorés.
    pub fn list() -> Vec<AppConfig> {
        let mut out: Vec<AppConfig> = std::fs::read_dir(apps_dir())
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let p = e.path();
                let id = p.file_stem()?.to_str()?.to_string();
                (p.extension()?.to_str()? == "json").then_some(())?;
                AppConfig::load(&id).ok().flatten()
            })
            .collect();
        out.sort_by(|a, b| a.id.cmp(&b.id));
        out
    }

    /// Transforme la config en `AppSpec`. Les chaînes vivent jusqu'à la fin du
    /// processus (une seule app par processus), d'où les `leak`.
    pub fn into_spec(self) -> AppSpec {
        fn leak(s: String) -> &'static str {
            Box::leak(s.into_boxed_str())
        }
        fn leak_all(v: Vec<String>) -> &'static [&'static str] {
            Box::leak(v.into_iter().map(leak).collect::<Vec<_>>().into_boxed_slice())
        }
        let theme = self.theme.as_deref().and_then(Theme::by_name);
        let hosts = self.effective_hosts();
        let cookie_domains = self.effective_cookie_domains();
        AppSpec {
            bus_name: leak(bus_name(&self.id)),
            id: leak(self.id),
            name: leak(self.name),
            home: leak(self.url),
            hosts: leak_all(hosts),
            cookie_domains: leak_all(cookie_domains),
            search_url: self.search.map(leak),
            icon_png: None,
            css: theme.map(|t| t.css),
            js: theme.map(|t| t.js),
            tray: self.tray,
            media: self.media,
            webkit_dir: self.webkit_dir.map(leak),
            user_agent: self.user_agent.map(leak),
            size: (self.width.max(400.0), self.height.max(400.0)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiants() {
        assert!(valid_id("notion"));
        assert!(valid_id("mon-erp-2"));
        assert!(valid_id("9gag"));
        assert!(!valid_id(""));
        assert!(!valid_id("-x"));
        assert!(!valid_id("x-"));
        assert!(!valid_id("Mon ERP"));
        assert!(!valid_id("a/b"));
        assert!(!valid_id(&"a".repeat(33)));
    }

    #[test]
    fn slug_et_nom() {
        assert_eq!(slug("Mon ERP (prod)"), "mon-erp-prod");
        assert_eq!(slug("  --Été 2026--  "), "t-2026");
        assert_eq!(default_name("www.notion.so"), "Notion");
        assert_eq!(default_name("app.example.co.uk"), "Example");
        assert_eq!(default_name("erp.example.com"), "Example");
        assert_eq!(default_name("localhost"), "Localhost");
    }

    #[test]
    fn hotes() {
        assert_eq!(host_of("https://WWW.Example.com/a?b"), Some("www.example.com".into()));
        assert_eq!(default_host("https://www.example.com/"), Some("example.com".into()));
        assert_eq!(default_host("http://localhost:8080/x"), Some("localhost".into()));
        assert_eq!(host_of("ftp://example.com/"), None);
        assert_eq!(host_of("javascript:alert(1)"), None);
        assert_eq!(host_of("pas une url"), None);
    }

    #[test]
    fn nom_de_bus() {
        assert_eq!(bus_name("notion"), "fr.piwi.webapps.Notion");
        assert_eq!(bus_name("mon-erp"), "fr.piwi.webapps.MonErp");
        assert_eq!(bus_name("9gag"), "fr.piwi.webapps.App9gag");
    }

    #[test]
    fn lecture_minimale_et_defauts() {
        let cfg = AppConfig::parse("notes", r#"{"name":"Notes","url":"https://www.example.org/app"}"#).unwrap();
        assert_eq!(cfg.id, "notes");
        assert_eq!(cfg.effective_hosts(), vec!["example.org"]);
        assert_eq!(cfg.effective_cookie_domains(), vec!["example.org"]);
        assert!(!cfg.tray);
        assert_eq!((cfg.width, cfg.height), DEFAULT_SIZE);
    }

    #[test]
    fn lecture_complete_et_aller_retour() {
        let json = r#"{
            "name": "ERP", "url": "https://erp.example.com/dolibarr/",
            "hosts": ["erp.example.com", "cdn.example.net"], "cookieDomains": ["erp.example.com"],
            "search": "https://erp.example.com/dolibarr/societe/list.php?search_all={q}",
            "tray": true, "userAgent": "UA", "width": 1500, "height": 950, "theme": "dolibarr"
        }"#;
        let cfg = AppConfig::parse("erp", json).unwrap();
        assert_eq!(cfg.effective_hosts(), vec!["erp.example.com", "cdn.example.net"]);
        assert_eq!(cfg.effective_cookie_domains(), vec!["erp.example.com"]);
        assert!(cfg.tray);
        let again = AppConfig::parse("erp", &serde_json::to_string(&cfg).unwrap()).unwrap();
        assert_eq!(cfg, again);
        let spec = cfg.into_spec();
        assert_eq!(spec.id, "erp");
        assert_eq!(spec.bus_name, "fr.piwi.webapps.Erp");
        assert!(spec.css.is_some() && spec.js.is_some());
        assert_eq!(spec.size, (1500.0, 950.0));
    }

    #[test]
    fn configs_refusees() {
        let bad = |id: &str, json: &str| AppConfig::parse(id, json).is_err();
        assert!(bad("x", r#"{"name":"X"}"#), "url manquante");
        assert!(bad("x", r#"{"name":"","url":"https://example.com"}"#), "nom vide");
        assert!(bad("x", r#"{"name":"X","url":"file:///etc/passwd"}"#), "schéma refusé");
        assert!(bad("X Y", r#"{"name":"X","url":"https://example.com"}"#), "identifiant invalide");
        assert!(
            bad("x", r#"{"name":"X","url":"https://example.com","search":"https://example.com/s"}"#),
            "{{q}} manquant"
        );
        assert!(bad("x", r#"{"name":"X","url":"https://example.com","theme":"inconnu"}"#), "thème inconnu");
        assert!(bad("x", "pas du json"));
    }

    #[test]
    fn config_pour_une_url() {
        let cfg = AppConfig::for_url("https://www.excalidraw.com/").unwrap();
        assert_eq!((cfg.id.as_str(), cfg.name.as_str()), ("excalidraw", "Excalidraw"));
        assert!(AppConfig::for_url("excalidraw.com").is_err());
    }
}
