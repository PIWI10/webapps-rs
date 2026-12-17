//! Apps sœurs : un lien vers un site qui a sa propre app s'ouvre dans cette
//! app plutôt que dans le navigateur. Le registre réunit les apps livrées
//! (`github-rs`, `reddit-rs`…) et celles ajoutées par l'utilisateur
//! (`webapp-rs add`), et ne garde que celles réellement installées.

use std::path::{Path, PathBuf};

use crate::config::AppConfig;

/// (identifiant, domaine, binaire) des apps livrées avec leur propre binaire.
const PRESETS: &[(&str, &str, &str)] = &[
    ("github", "github.com", "github-rs"),
    ("reddit", "reddit.com", "reddit-rs"),
    ("ft", "ft.com", "ft-rs"),
    ("audible", "audible.fr", "audible-rs"),
    ("audible", "audible.com", "audible-rs"),
    ("bestgh", "bestgithubrepositories.com", "bestgh-rs"),
    ("chess", "chess.com", "chess-rs"),
];

/// Une app capable d'ouvrir les liens de ses domaines.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Entry {
    pub id: String,
    pub hosts: Vec<String>,
    /// Lignes de commande possibles (programme + arguments), par ordre de
    /// préférence ; l'URL est ajoutée à la fin.
    pub commands: Vec<Vec<String>>,
}

/// `host` est `domain` ou l'un de ses sous-domaines.
pub(crate) fn host_matches(host: &str, domain: &str) -> bool {
    host == domain || host.strip_suffix(domain).is_some_and(|rest| rest.ends_with('.'))
}

fn is_executable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

fn find_in(name: &str, dirs: impl IntoIterator<Item = PathBuf>) -> Option<PathBuf> {
    dirs.into_iter().map(|d| d.join(name)).find(|p| is_executable(p))
}

/// Cherche un programme : à côté du binaire en cours, puis dans le `PATH`,
/// puis dans `~/.local/bin` (absent du `PATH` de certains lanceurs graphiques).
pub fn find_bin(name: &str) -> Option<PathBuf> {
    if name.contains('/') {
        let p = PathBuf::from(name);
        return is_executable(&p).then_some(p);
    }
    let beside = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
    let path = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect::<Vec<_>>()).unwrap_or_default();
    let local = dirs::home_dir().map(|h| h.join(".local/bin"));
    find_in(name, beside.into_iter().chain(path).chain(local))
}

fn entries(user_apps: &[AppConfig]) -> Vec<Entry> {
    let mut out: Vec<Entry> = PRESETS
        .iter()
        .map(|(id, host, bin)| Entry {
            id: id.to_string(),
            hosts: vec![host.to_string()],
            commands: vec![vec![bin.to_string()]],
        })
        .collect();
    for app in user_apps {
        let generic = vec!["webapp-rs".to_string(), "run".to_string(), app.id.clone()];
        out.push(Entry {
            id: app.id.clone(),
            hosts: app.effective_hosts(),
            // un binaire dédié du même nom (dolibarr-rs) passe devant le binaire générique
            commands: vec![vec![format!("{}-rs", app.id)], generic],
        });
    }
    out
}

/// L'app (autre que `self_id`) dont un domaine couvre `host` ; à égalité, le
/// domaine le plus précis l'emporte.
fn pick<'a>(host: &str, self_id: &str, entries: &'a [Entry]) -> Option<&'a Entry> {
    entries
        .iter()
        .filter(|e| e.id != self_id)
        .filter_map(|e| {
            let best = e.hosts.iter().filter(|d| host_matches(host, d)).map(String::len).max()?;
            Some((best, e))
        })
        .max_by_key(|(len, _)| *len)
        .map(|(_, e)| e)
}

/// Commande (programme résolu + arguments) de l'app sœur installée qui prend
/// en charge `url`, s'il y en a une.
pub(crate) fn command_for(url: &str, self_id: &str) -> Option<(PathBuf, Vec<String>)> {
    let host = crate::config::host_of(url)?;
    let all = entries(&AppConfig::list());
    let entry = pick(&host, self_id, &all)?;
    entry.commands.iter().find_map(|cmd| {
        let (program, args) = cmd.split_first()?;
        Some((find_bin(program)?, args.to_vec()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(id: &str, url: &str, hosts: &[&str]) -> AppConfig {
        AppConfig {
            id: id.into(),
            name: id.into(),
            url: url.into(),
            hosts: hosts.iter().map(|h| h.to_string()).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn correspondance_de_domaines() {
        assert!(host_matches("github.com", "github.com"));
        assert!(host_matches("gist.github.com", "github.com"));
        assert!(!host_matches("notgithub.com", "github.com"));
        assert!(!host_matches("github.com.evil.example", "github.com"));
    }

    #[test]
    fn choix_de_l_app_soeur() {
        let user = [app("notes", "https://notes.example.com/", &[]), app("docs", "https://example.com/", &[])];
        let all = entries(&user);
        let id = |host: &str, me: &str| pick(host, me, &all).map(|e| e.id.as_str());
        assert_eq!(id("github.com", "reddit"), Some("github"));
        assert_eq!(id("www.audible.com", "github"), Some("audible"));
        // une app ne se renvoie pas ses propres liens
        assert_eq!(id("gist.github.com", "github"), None);
        // le domaine le plus précis gagne
        assert_eq!(id("notes.example.com", "github"), Some("notes"));
        assert_eq!(id("www.example.com", "github"), Some("docs"));
        assert_eq!(id("notes.example.com", "notes"), Some("docs"));
        assert_eq!(id("example.org", "github"), None);
    }

    #[test]
    fn commandes_des_apps_ajoutees() {
        let all = entries(&[app("dolibarr", "https://erp.example.com/", &[])]);
        let e = pick("erp.example.com", "github", &all).unwrap();
        assert_eq!(
            e.commands,
            [vec!["dolibarr-rs".to_string()], vec!["webapp-rs".into(), "run".into(), "dolibarr".into()]]
        );
    }

    #[test]
    fn recherche_d_un_programme() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("webshell-test-bin-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("outil");
        std::fs::write(&exe, "#!/bin/sh\n").unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        let plain = dir.join("donnees");
        std::fs::write(&plain, "x").unwrap();
        std::fs::set_permissions(&plain, std::fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(find_in("outil", [PathBuf::from("/nonexistent"), dir.clone()]), Some(exe));
        assert_eq!(find_in("donnees", [dir.clone()]), None, "un fichier non exécutable ne compte pas");
        assert_eq!(find_in("absent", [dir.clone()]), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
