//! Reprise de session depuis un navigateur de la famille Chromium (Chromium,
//! Google Chrome, Brave) : les cookies des domaines de l'app sont lus dans le
//! profil par défaut et posés dans la WebView, pour ne pas se reconnecter.
//!
//! Ces navigateurs chiffrent leurs cookies sous Linux :
//! - préfixe `v11` : AES-128-CBC, clé = PBKDF2-HMAC-SHA1(secret « Safe Storage »
//!   du trousseau, sel "saltysalt", 1 tour, 16 octets), IV = 16 espaces ;
//! - préfixe `v10` : même schéma avec le mot de passe fixe "peanuts".
//!
//! Depuis la version 24 du schéma, le clair commence par le SHA-256 du domaine
//! (32 octets) qu'il faut retirer. Le secret du trousseau (lu par `secret-tool`,
//! donc Secret Service : GNOME Keyring, KeePassXC…) n'est demandé que si un
//! cookie `v11` des domaines voulus existe, et reste en mémoire.

use std::cell::OnceCell;
use std::path::{Path, PathBuf};
use std::process::Command;

use aes::cipher::{BlockDecryptMut, KeyIvInit, block_padding::Pkcs7};
use rusqlite::{Connection, OpenFlags};
use webkit2gtk::{CookieManagerExt, WebViewExt, WebsiteDataManagerExt};

type Aes128CbcDec = cbc::Decryptor<aes::Aes128>;

/// Écart entre l'epoch Windows (1601) utilisé par Chromium et l'epoch Unix.
const CHROMIUM_EPOCH_OFFSET_S: i64 = 11_644_473_600;

/// Un navigateur dont on sait lire les cookies.
#[derive(Debug)]
pub struct Browser {
    /// Nom à donner à `import-session`.
    pub id: &'static str,
    pub name: &'static str,
    /// Dossier du profil sous `~/.config`.
    config_dir: &'static str,
    /// Attribut `application` de son secret dans le trousseau.
    keyring_app: &'static str,
}

/// Par ordre d'essai quand aucun navigateur n'est précisé.
pub const BROWSERS: &[Browser] = &[
    Browser { id: "chromium", name: "Chromium", config_dir: "chromium", keyring_app: "chromium" },
    Browser { id: "chrome", name: "Google Chrome", config_dir: "google-chrome", keyring_app: "chrome" },
    Browser { id: "brave", name: "Brave", config_dir: "BraveSoftware/Brave-Browser", keyring_app: "brave" },
];

impl Browser {
    pub fn by_id(id: &str) -> Option<&'static Browser> {
        BROWSERS.iter().find(|b| b.id.eq_ignore_ascii_case(id))
    }

    /// Base de cookies du profil par défaut, si elle existe.
    pub fn cookie_db(&self) -> Option<PathBuf> {
        let profile = dirs::config_dir()?.join(self.config_dir).join("Default");
        [profile.join("Cookies"), profile.join("Network/Cookies")].into_iter().find(|p| p.is_file())
    }
}

pub struct StoredCookie {
    host: String,
    name: String,
    value: String,
    path: String,
    expires_unix: Option<i64>,
    secure: bool,
    http_only: bool,
    same_site: i64,
}

fn derive(password: &[u8]) -> [u8; 16] {
    let mut key = [0u8; 16];
    pbkdf2::pbkdf2_hmac::<sha1::Sha1>(password, b"saltysalt", 1, &mut key);
    key
}

/// Clé v11 tirée du trousseau (secret-tool), None si indisponible.
fn key_v11(keyring_app: &str) -> Option<[u8; 16]> {
    let out = Command::new("secret-tool").args(["lookup", "application", keyring_app]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let mut pw = out.stdout;
    while pw.last().is_some_and(|b| *b == b'\n' || *b == b'\r') {
        pw.pop();
    }
    (!pw.is_empty()).then(|| derive(&pw))
}

fn decrypt(enc: &[u8], key: &[u8; 16], strip_hash: bool) -> Option<String> {
    let data = enc.get(3..).filter(|d| d.len() >= 16)?;
    let mut buf = data.to_vec();
    let plain = Aes128CbcDec::new(key.into(), &[b' '; 16].into()).decrypt_padded_mut::<Pkcs7>(&mut buf).ok()?;
    let plain = if strip_hash && plain.len() >= 32 { &plain[32..] } else { plain };
    String::from_utf8(plain.to_vec()).ok()
}

fn domain_matches(host: &str, domains: &[&str]) -> bool {
    let h = host.trim_start_matches('.');
    domains.iter().any(|d| crate::registry::host_matches(h, d))
}

/// Lit les cookies non expirés des domaines demandés (suffixes : « reddit.com »
/// couvre www.reddit.com et .reddit.com) dans la base `db` du navigateur.
pub fn read_cookies(db: &Path, domains: &[&str], browser: &Browser) -> anyhow::Result<Vec<StoredCookie>> {
    read_cookies_with(db, domains, || key_v11(browser.keyring_app))
}

fn read_cookies_with(
    db: &Path,
    domains: &[&str],
    keyring_key: impl FnOnce() -> Option<[u8; 16]>,
) -> anyhow::Result<Vec<StoredCookie>> {
    // immutable=1 : lecture seule sans verrou, le navigateur peut tourner.
    let uri = format!("file:{}?immutable=1", db.display());
    let conn = Connection::open_with_flags(uri, OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI)?;
    let version: i64 = conn
        .query_row("SELECT value FROM meta WHERE key = 'version'", [], |r| r.get::<_, String>(0))
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let strip_hash = version >= 24;
    let k10 = derive(b"peanuts");
    let k11: OnceCell<Option<[u8; 16]>> = OnceCell::new();
    let mut keyring_key = Some(keyring_key);

    let now =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let mut stmt = conn.prepare(
        "SELECT host_key, name, value, encrypted_value, path, expires_utc, is_secure, is_httponly, samesite FROM cookies",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok((
            r.get::<_, String>(0)?,
            r.get::<_, String>(1)?,
            r.get::<_, String>(2)?,
            r.get::<_, Vec<u8>>(3)?,
            r.get::<_, String>(4)?,
            r.get::<_, i64>(5)?,
            r.get::<_, bool>(6)?,
            r.get::<_, bool>(7)?,
            r.get::<_, i64>(8)?,
        ))
    })?;
    let mut out = Vec::new();
    for row in rows {
        let (host, name, value, enc, path, expires_utc, secure, http_only, same_site) = row?;
        if !domain_matches(&host, domains) {
            continue;
        }
        let expires_unix = if expires_utc > 0 {
            let unix = expires_utc / 1_000_000 - CHROMIUM_EPOCH_OFFSET_S;
            if unix <= now {
                continue;
            }
            Some(unix)
        } else {
            None
        };
        let value = if !value.is_empty() {
            value
        } else {
            let key = match enc.get(..3) {
                Some(b"v10") => Some(&k10),
                Some(b"v11") => k11.get_or_init(|| keyring_key.take().and_then(|f| f())).as_ref(),
                _ => None,
            };
            match key.and_then(|k| decrypt(&enc, k, strip_hash)) {
                Some(v) => v,
                None => continue,
            }
        };
        out.push(StoredCookie {
            host,
            name,
            value,
            path: if path.is_empty() { "/".into() } else { path },
            expires_unix,
            secure,
            http_only,
            same_site,
        });
    }
    Ok(out)
}

/// Pose les cookies dans le magasin persistant de la WebView (thread GTK).
pub fn inject(webview: &webkit2gtk::WebView, cookies: &[StoredCookie]) -> usize {
    let Some(manager) = webview.website_data_manager().and_then(|m| m.cookie_manager()) else {
        return 0;
    };
    let now =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let mut done = 0;
    for c in cookies {
        let max_age = c.expires_unix.map(|e| (e - now).clamp(0, i32::MAX as i64) as i32).unwrap_or(-1);
        let mut sc = soup::Cookie::new(&c.name, &c.value, &c.host, &c.path, max_age);
        sc.set_secure(c.secure);
        sc.set_http_only(c.http_only);
        sc.set_same_site_policy(match c.same_site {
            1 => soup::SameSitePolicy::Lax,
            2 => soup::SameSitePolicy::Strict,
            _ => soup::SameSitePolicy::None,
        });
        let (tx, rx) = std::sync::mpsc::channel();
        manager.add_cookie(&mut sc, None::<&webkit2gtk::gio::Cancellable>, move |r| {
            let _ = tx.send(r.is_ok());
        });
        // add_cookie est asynchrone : on fait tourner GTK jusqu'à la réponse.
        loop {
            gtk::main_iteration_do(false);
            match rx.try_recv() {
                Ok(true) => {
                    done += 1;
                    break;
                }
                Ok(false) | Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
                Err(std::sync::mpsc::TryRecvError::Empty) => std::thread::sleep(std::time::Duration::from_millis(1)),
            }
        }
    }
    done
}

/// Reprend la session des `domains` : du navigateur demandé, ou du premier
/// navigateur installé qui a des cookies pour ces domaines. Renvoie le
/// navigateur lu et le nombre de cookies posés ; `None` si aucune base n'a pu
/// être lue.
pub fn import(
    webview: &webkit2gtk::WebView,
    domains: &[&str],
    browser: Option<&str>,
) -> Option<(&'static Browser, usize)> {
    let candidates: Vec<&'static Browser> = match browser {
        Some(id) => Browser::by_id(id).into_iter().collect(),
        None => BROWSERS.iter().collect(),
    };
    let mut readable = None;
    for b in candidates {
        let Some(db) = b.cookie_db() else { continue };
        match read_cookies(&db, domains, b) {
            Ok(cookies) if !cookies.is_empty() => return Some((b, inject(webview, &cookies))),
            Ok(_) => readable = readable.or(Some((b, 0))),
            Err(e) => eprintln!("webshell: {} : {e}", db.display()),
        }
    }
    readable
}

#[cfg(test)]
mod tests {
    use super::*;

    // Vecteurs calculés hors du programme (Python hashlib + openssl enc -aes-128-cbc).
    const K10_HEX: &str = "fd621fe5a2b402539dfa147ca9272778";
    const V10_PLAIN: &str = "47f7754958a229e8638572883f163155e18653773ea6801a93f301f294d9fad1";
    /// SHA-256(".example.com") + "valeur-v24", schéma ≥ 24.
    const V10_HASHED: &str =
        "1bb654833fa6f8a731528db92d657dc37c87544a81ba7875d0681273543b4e4f564d8efb365805abb415f6d29a630a01";
    /// Clé = PBKDF2("test-keyring-secret"), clair "depuis-le-trousseau".
    const V11: &str = "3826487675e594335214709e65ae295c839f2be31776f86fd0d64a351feb1ee2";

    fn hex(s: &str) -> Vec<u8> {
        (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap()).collect()
    }

    fn blob(prefix: &[u8], cipher_hex: &str) -> Vec<u8> {
        [prefix, &hex(cipher_hex)].concat()
    }

    #[test]
    fn cle_v10_connue() {
        assert_eq!(derive(b"peanuts").to_vec(), hex(K10_HEX));
    }

    #[test]
    fn dechiffrement_sur_vecteurs_connus() {
        let k10 = derive(b"peanuts");
        assert_eq!(decrypt(&blob(b"v10", V10_PLAIN), &k10, false).as_deref(), Some("session=abc123; ok"));
        assert_eq!(decrypt(&blob(b"v10", V10_HASHED), &k10, true).as_deref(), Some("valeur-v24"));
        let k11 = derive(b"test-keyring-secret");
        assert_eq!(decrypt(&blob(b"v11", V11), &k11, false).as_deref(), Some("depuis-le-trousseau"));
        // mauvaise clé, données tronquées
        assert_eq!(decrypt(&blob(b"v11", V11), &k10, false), None);
        assert_eq!(decrypt(b"v10abc", &k10, false), None);
        assert_eq!(decrypt(b"", &k10, false), None);
    }

    #[test]
    fn domaines() {
        assert!(domain_matches(".reddit.com", &["reddit.com"]));
        assert!(domain_matches("www.reddit.com", &["reddit.com"]));
        assert!(!domain_matches("notreddit.com", &["reddit.com"]));
    }

    #[test]
    fn navigateurs_connus() {
        assert_eq!(Browser::by_id("Brave").map(|b| b.keyring_app), Some("brave"));
        assert_eq!(Browser::by_id("chrome").map(|b| b.config_dir), Some("google-chrome"));
        assert!(Browser::by_id("firefox").is_none());
    }

    /// Base au format de Chromium (schéma 24) avec un cookie de chaque sorte.
    #[test]
    fn lecture_d_une_base_de_cookies() {
        let dir = std::env::temp_dir().join(format!("webshell-test-cookies-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("Cookies");
        let _ = std::fs::remove_file(&db);
        let far = (4_102_444_800 + CHROMIUM_EPOCH_OFFSET_S) * 1_000_000; // 2100
        let past = (946_684_800 + CHROMIUM_EPOCH_OFFSET_S) * 1_000_000; // 2000
        {
            let conn = Connection::open(&db).unwrap();
            conn.execute_batch(
                "CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT);
                 INSERT INTO meta VALUES('version','24');
                 CREATE TABLE cookies(host_key TEXT, name TEXT, value TEXT, encrypted_value BLOB, path TEXT,
                                      expires_utc INTEGER, is_secure INTEGER, is_httponly INTEGER, samesite INTEGER);",
            )
            .unwrap();
            let add = |host: &str, name: &str, value: &str, enc: Vec<u8>, expires: i64| {
                conn.execute(
                    "INSERT INTO cookies VALUES(?1, ?2, ?3, ?4, '', ?5, 1, 1, 1)",
                    rusqlite::params![host, name, value, enc, expires],
                )
                .unwrap();
            };
            add(".example.com", "clair", "v", vec![], far);
            add(".example.com", "chiffre", "", blob(b"v10", V10_HASHED), far);
            add("app.example.com", "trousseau", "", blob(b"v11", V11), 0);
            add(".example.com", "expire", "v", vec![], past);
            add(".autre.org", "ailleurs", "v", vec![], far);
            add(".example.com", "illisible", "", b"v10pas-du-chiffre-valide!".to_vec(), far);
        }

        let mut asked = 0;
        let cookies = read_cookies_with(&db, &["example.com"], || {
            asked += 1;
            Some(derive(b"test-keyring-secret"))
        })
        .unwrap();
        let mut got: Vec<(&str, &str)> = cookies.iter().map(|c| (c.name.as_str(), c.value.as_str())).collect();
        got.sort();
        // expiré, autre domaine et illisible sont écartés ; « trousseau » (v11, clair
        // de moins de 32 octets, donc sans préfixe de domaine à retirer) est lu
        // avec la clé du trousseau.
        assert_eq!(got, [("chiffre", "valeur-v24"), ("clair", "v"), ("trousseau", "depuis-le-trousseau")]);
        assert_eq!(asked, 1, "le trousseau n'est interrogé qu'une fois");
        let c = cookies.iter().find(|c| c.name == "clair").unwrap();
        assert_eq!((c.path.as_str(), c.secure, c.http_only, c.same_site), ("/", true, true, 1));
        assert_eq!(c.expires_unix, Some(4_102_444_800));

        // aucun cookie v11 pour ce domaine : le trousseau n'est pas interrogé du tout
        let mut asked = 0;
        let none = read_cookies_with(&db, &["autre.org"], || {
            asked += 1;
            None
        })
        .unwrap();
        assert_eq!((none.len(), asked), (1, 0));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
