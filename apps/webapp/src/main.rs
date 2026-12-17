//! webapp-rs : n'importe quel site en app native, sans écrire de Rust.
//!
//!   webapp-rs add https://excalidraw.com        écrit la config, le lanceur et l'icône
//!   webapp-rs list                              apps ajoutées
//!   webapp-rs run excalidraw [commande…]        lance l'app, ou pilote celle qui tourne
//!   webapp-rs remove excalidraw [--purge]
//!
//! Chaque app a son profil, sa fenêtre et son instance, comme les apps livrées
//! avec leur binaire. Un lien `<id>-rs` vers ce binaire lance directement
//! l'app `<id>`.

use std::path::{Path, PathBuf};

use webshell::config::{self, AppConfig, PRESET_IDS};
use webshell::i18n::{french, tr};
use webshell::{desktop, icon, themes};

const BIN: &str = "webapp-rs";

fn usage() -> String {
    let version = webshell::VERSION;
    let themes = themes::NAMES.join(", ");
    if french() {
        format!(
            "{BIN} {version} : n'importe quel site en app native (Rust + WebKitGTK)\n\n\
             {BIN} add URL [options]     ajoute une app : config, lanceur de bureau, icône du site\n\
             \x20   --name NOM              nom affiché (défaut : tiré du domaine)\n\
             \x20   --id ID                 identifiant (défaut : tiré du nom)\n\
             \x20   --host DOMAINE          domaine gardé dans la fenêtre (répétable ; défaut : celui de l'URL)\n\
             \x20   --search URL            recherche du site, avec {{q}} à la place de la requête\n\
             \x20   --theme NOM             thème intégré : {themes}\n\
             \x20   --tray                  icône de barre système, fermer la fenêtre ne quitte pas\n\
             \x20   --media                 micro, caméra, partage d'écran et appels (WebRTC)\n\
             \x20   --webkit DOSSIER        WebKitGTK à utiliser pour cette app (ex. compilé avec WebRTC)\n\
             \x20   --size LxH              taille de fenêtre (défaut 1200x850)\n\
             \x20   --user-agent UA         agent utilisateur\n\
             \x20   --icon FICHIER          icône à utiliser plutôt que celle du site\n\
             \x20   --no-launcher           pas de lanceur de bureau\n\
             \x20   --force                 remplace une app du même identifiant\n\
             {BIN} list [--json]         apps ajoutées\n\
             {BIN} run ID [commande…]    lance l'app ; commandes : show hide toggle quit reload open search url…\n\
             {BIN} remove ID [--purge]   retire l'app (--purge : aussi son profil et ses réglages)\n\
             {BIN} themes                thèmes intégrés\n\n\
             Config : {}/<id>.json   CSS/JS perso : {}/<id>.css|.js\n",
            config::apps_dir().display(),
            config::config_root().display(),
        )
    } else {
        format!(
            "{BIN} {version}: any website as a native app (Rust + WebKitGTK)\n\n\
             {BIN} add URL [options]     add an app: config, desktop launcher, site icon\n\
             \x20   --name NAME             display name (default: from the domain)\n\
             \x20   --id ID                 identifier (default: from the name)\n\
             \x20   --host DOMAIN           domain kept inside the window (repeatable; default: the URL's)\n\
             \x20   --search URL            site search, with {{q}} where the query goes\n\
             \x20   --theme NAME            built-in theme: {themes}\n\
             \x20   --tray                  tray icon, closing the window does not quit\n\
             \x20   --media                 microphone, camera, screen sharing and calls (WebRTC)\n\
             \x20   --webkit DIR            WebKitGTK to use for this app (e.g. built with WebRTC)\n\
             \x20   --size WxH              window size (default 1200x850)\n\
             \x20   --user-agent UA         user agent\n\
             \x20   --icon FILE             icon to use instead of the site's\n\
             \x20   --no-launcher           no desktop launcher\n\
             \x20   --force                 replace an app with the same id\n\
             {BIN} list [--json]         added apps\n\
             {BIN} run ID [command…]     start the app; commands: show hide toggle quit reload open search url…\n\
             {BIN} remove ID [--purge]   remove the app (--purge: its profile and settings too)\n\
             {BIN} themes                built-in themes\n\n\
             Config: {}/<id>.json   Your CSS/JS: {}/<id>.css|.js\n",
            config::apps_dir().display(),
            config::config_root().display(),
        )
    }
}

fn fail(msg: impl std::fmt::Display) -> i32 {
    eprintln!("{BIN}: {msg}");
    1
}

/// Chemin de ce binaire, tel qu'il sera écrit dans le lanceur.
fn self_exe() -> PathBuf {
    std::env::current_exe().unwrap_or_else(|_| PathBuf::from(BIN))
}

/// Lien `<id>-rs` à côté de ce binaire : `notes-rs toggle` marche alors comme
/// pour une app livrée. Rien n'est écrasé ; un dossier non inscriptible
/// (installation système) est simplement ignoré.
fn shortcut_path(id: &str) -> Option<PathBuf> {
    Some(self_exe().parent()?.join(format!("{id}-rs")))
}

fn points_to_self(link: &Path) -> bool {
    match (std::fs::read_link(link), self_exe().canonicalize()) {
        (Ok(target), Ok(me)) => link.parent().map(|d| d.join(&target)).and_then(|p| p.canonicalize().ok()) == Some(me),
        _ => false,
    }
}

fn parse_size(s: &str) -> Option<(f64, f64)> {
    let (w, h) = s.to_ascii_lowercase().split_once('x').map(|(w, h)| (w.parse::<f64>(), h.parse::<f64>()))?;
    match (w, h) {
        (Ok(w), Ok(h)) if w >= 400.0 && h >= 400.0 => Some((w, h)),
        _ => None,
    }
}

/// Construit la config d'après les arguments de `add`. Renvoie aussi le
/// fichier d'icône, « pas de lanceur » et « remplacer ».
fn parse_add(args: &[String]) -> Result<(AppConfig, Option<PathBuf>, bool, bool), String> {
    let mut url: Option<String> = None;
    let (mut name, mut id, mut theme, mut search, mut ua, mut icon_file) = (None, None, None, None, None, None);
    let (mut hosts, mut size) = (Vec::new(), None);
    let (mut tray, mut no_launcher, mut force) = (false, false, false);
    let (mut media, mut webkit_dir) = (false, None);
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        let mut value = || {
            i += 1;
            args.get(i).cloned().ok_or_else(|| format!("{a}: {}", tr("missing value", "valeur manquante")))
        };
        match a {
            "--name" => name = Some(value()?),
            "--id" => id = Some(value()?),
            "--theme" => theme = Some(value()?),
            "--search" => search = Some(value()?),
            "--user-agent" => ua = Some(value()?),
            "--icon" => icon_file = Some(PathBuf::from(value()?)),
            "--host" => hosts.push(value()?.trim_start_matches('.').to_ascii_lowercase()),
            "--size" => {
                let v = value()?;
                size = Some(parse_size(&v).ok_or_else(|| {
                    format!("--size {v}: {}", tr("expected WxH, at least 400x400", "attendu LxH, au moins 400x400"))
                })?);
            }
            "--tray" => tray = true,
            "--media" => media = true,
            "--webkit" => webkit_dir = Some(value()?),
            "--no-launcher" => no_launcher = true,
            "--force" => force = true,
            a if a.starts_with("--") => return Err(format!("{} : {a}", tr("unknown option", "option inconnue"))),
            a if url.is_none() => url = Some(a.to_string()),
            a => return Err(format!("{} : {a}", tr("unexpected argument", "argument inattendu"))),
        }
        i += 1;
    }
    let url = url.ok_or_else(|| tr("add: missing URL", "add : URL manquante").to_string())?;
    let url = if url.contains("://") { url } else { format!("https://{url}") };
    let mut cfg = AppConfig::for_url(&url).map_err(|e| e.to_string())?;
    if let Some(name) = name {
        cfg.id = config::slug(&name);
        cfg.name = name;
    }
    if let Some(id) = id {
        cfg.id = id;
    }
    cfg.hosts = hosts;
    cfg.search = search;
    cfg.theme = theme;
    cfg.user_agent = ua;
    cfg.tray = tray;
    cfg.media = media;
    cfg.webkit_dir = webkit_dir;
    if let Some((w, h)) = size {
        (cfg.width, cfg.height) = (w, h);
    }
    cfg.validate().map_err(|e| e.to_string())?;
    if PRESET_IDS.contains(&cfg.id.as_str()) {
        return Err(format!(
            "\"{id}\" {} ({id}-rs). {}",
            tr("is the id of a bundled app", "est l'identifiant d'une app livrée"),
            tr("Pick another one with --id.", "Choisis-en un autre avec --id."),
            id = cfg.id
        ));
    }
    Ok((cfg, icon_file, no_launcher, force))
}

fn add(args: &[String]) -> i32 {
    let (cfg, icon_file, no_launcher, force) = match parse_add(args) {
        Ok(v) => v,
        Err(e) => return fail(e),
    };
    if !force && config::path(&cfg.id).exists() {
        return fail(format!(
            "\"{}\" {} ({}). {}",
            cfg.id,
            tr("already exists", "existe déjà"),
            config::path(&cfg.id).display(),
            tr(
                "Use --force to replace it, or --id for another one.",
                "--force pour la remplacer, ou --id pour une autre."
            )
        ));
    }
    let file = match cfg.save() {
        Ok(f) => f,
        Err(e) => return fail(e),
    };
    println!("{:<10} {}", tr("config", "config"), file.display());

    let icon_path = match icon_file {
        Some(f) => icon::set_from_file(&cfg.id, &f),
        None => icon::fetch(&cfg.id, &cfg.url),
    }
    .unwrap_or_else(|e| {
        eprintln!("{BIN}: {e} ; {}", tr("using the neutral icon for now", "icône neutre en attendant"));
        icon::ensure(&cfg.id, None)
    });
    println!("{:<10} {}", tr("icon", "icône"), icon_path.display());

    if !no_launcher {
        match desktop::write_launcher(&cfg.id, &cfg.name, &self_exe(), &icon_path) {
            Ok(f) => println!("{:<10} {}", tr("launcher", "lanceur"), f.display()),
            Err(e) => eprintln!("{BIN}: {} : {e}", tr("launcher not written", "lanceur non écrit")),
        }
    }
    let mut command = format!("{BIN} run {}", cfg.id);
    if let Some(link) = shortcut_path(&cfg.id)
        && (points_to_self(&link) || (!link.exists() && std::os::unix::fs::symlink(self_exe(), &link).is_ok()))
    {
        command = format!("{}-rs", cfg.id);
    }
    println!("\n{} « {} » {}  →  {command}", tr("App", "App"), cfg.name, tr("ready", "prête"));
    0
}

fn list(args: &[String]) -> i32 {
    let apps = AppConfig::list();
    if args.iter().any(|a| a == "--json") {
        let json: Vec<serde_json::Value> = apps
            .iter()
            .map(|a| {
                let mut v = serde_json::to_value(a).unwrap_or_default();
                v["id"] = a.id.clone().into();
                v
            })
            .collect();
        println!("{}", serde_json::to_string_pretty(&json).unwrap_or_else(|_| "[]".into()));
        return 0;
    }
    if apps.is_empty() {
        println!(
            "{}",
            tr(
                "No app added yet. Try: webapp-rs add https://example.com",
                "Aucune app ajoutée. Essaie : webapp-rs add https://example.com"
            )
        );
        return 0;
    }
    let width =
        |f: fn(&AppConfig) -> &str, min: usize| apps.iter().map(|a| f(a).chars().count()).max().unwrap_or(0).max(min);
    let (wi, wn) = (width(|a| &a.id, 2), width(|a| &a.name, 4));
    println!("{:<wi$}  {:<wn$}  URL", "ID", tr("NAME", "NOM"));
    for a in &apps {
        let mut extra = String::new();
        if let Some(t) = &a.theme {
            extra += &format!("  [{t}]");
        }
        if a.tray {
            extra += "  [tray]";
        }
        println!("{:<wi$}  {:<wn$}  {}{extra}", a.id, a.name, a.url);
    }
    0
}

fn remove(args: &[String]) -> i32 {
    let purge = args.iter().any(|a| a == "--purge");
    let Some(id) = args.iter().find(|a| !a.starts_with("--")) else {
        return fail(tr("remove: missing id", "remove : identifiant manquant"));
    };
    if !config::valid_id(id) {
        return fail(format!("{} : {id}", tr("invalid id", "identifiant invalide")));
    }
    let file = config::path(id);
    if !file.exists() {
        return fail(format!("{} : {id}  ({BIN} list)", tr("no such app", "app inconnue")));
    }
    if let Err(e) = std::fs::remove_file(&file) {
        return fail(format!("{}: {e}", file.display()));
    }
    desktop::remove_launcher(id);
    let _ = std::fs::remove_file(icon::path(id));
    if let Some(link) = shortcut_path(id).filter(|l| points_to_self(l)) {
        let _ = std::fs::remove_file(link);
    }
    if purge {
        let _ = std::fs::remove_dir_all(config::data_root().join(id));
        let _ = std::fs::remove_file(config::config_root().join(format!("{id}.json")));
        println!(
            "{} {id} ({})",
            tr("Removed", "Retirée :"),
            tr("profile and settings included", "profil et réglages compris")
        );
    } else {
        println!(
            "{} {id}. {} {}",
            tr("Removed", "Retirée :"),
            tr("Profile kept in", "Profil gardé dans"),
            config::data_root().join(id).display()
        );
    }
    0
}

fn run(id: &str, args: Vec<String>, invocation: &str) -> i32 {
    if !config::valid_id(id) {
        return fail(format!("{} : {id}", tr("invalid id", "identifiant invalide")));
    }
    match AppConfig::load(id) {
        Ok(Some(cfg)) => {
            webshell::run_with(cfg.into_spec(), args, invocation);
            0
        }
        Ok(None) => fail(format!(
            "{} : {id}. {}",
            tr("no such app", "app inconnue"),
            tr(
                "See `webapp-rs list`, or add it with `webapp-rs add URL`.",
                "Voir `webapp-rs list`, ou l'ajouter avec `webapp-rs add URL`."
            )
        )),
        Err(e) => fail(e),
    }
}

fn main() {
    let mut argv = std::env::args();
    let argv0 = argv.next().unwrap_or_default();
    let args: Vec<String> = argv.collect();

    // Lancé par un lien « <id>-rs » : c'est l'app <id>.
    let called_as = Path::new(&argv0).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    if let Some(id) = called_as.strip_suffix("-rs").filter(|id| *id != "webapp" && config::valid_id(id)) {
        std::process::exit(run(id, args, &called_as));
    }

    let code = match args.first().map(String::as_str) {
        None | Some("-h" | "--help" | "help") => {
            print!("{}", usage());
            0
        }
        Some("-V" | "--version") => {
            println!("{BIN} {}", webshell::VERSION);
            0
        }
        Some("add") => add(&args[1..]),
        Some("list" | "ls") => list(&args[1..]),
        Some("remove" | "rm") => remove(&args[1..]),
        Some("themes") => {
            for name in themes::NAMES {
                println!("{name}");
            }
            0
        }
        Some("run") => match args.get(1) {
            Some(id) => run(id, args[2..].to_vec(), &format!("{BIN} run {id}")),
            None => fail(tr("run: missing id", "run : identifiant manquant")),
        },
        Some(other) => {
            eprintln!("{BIN}: {} : {other}\n", tr("unknown command", "commande inconnue"));
            eprint!("{}", usage());
            2
        }
    };
    std::process::exit(code);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(s: &str) -> Vec<String> {
        s.split_whitespace().map(str::to_string).collect()
    }

    #[test]
    fn add_minimal() {
        let (cfg, icon, no_launcher, force) = parse_add(&args("excalidraw.com")).unwrap();
        assert_eq!(
            (cfg.id.as_str(), cfg.name.as_str(), cfg.url.as_str()),
            ("excalidraw", "Excalidraw", "https://excalidraw.com")
        );
        assert_eq!(cfg.effective_hosts(), ["excalidraw.com"]);
        assert!(icon.is_none() && !no_launcher && !force && !cfg.tray);
    }

    #[test]
    fn add_complet() {
        let line = "https://erp.example.com/dolibarr/ --name ERP --id mon-erp --theme dolibarr --tray \
                    --host Example.com --host .cdn.example.net --size 1500x950 --no-launcher --force \
                    --search https://erp.example.com/dolibarr/societe/list.php?search_all={q}";
        let (cfg, _, no_launcher, force) = parse_add(&args(line)).unwrap();
        assert_eq!((cfg.id.as_str(), cfg.name.as_str()), ("mon-erp", "ERP"));
        assert_eq!(cfg.hosts, ["example.com", "cdn.example.net"]);
        assert_eq!(cfg.theme.as_deref(), Some("dolibarr"));
        assert_eq!((cfg.width, cfg.height), (1500.0, 950.0));
        assert!(cfg.tray && no_launcher && force);
    }

    #[test]
    fn add_refuse() {
        assert!(parse_add(&args("")).is_err(), "URL manquante");
        assert!(parse_add(&args("https://github.com")).is_err(), "identifiant d'une app livrée");
        assert!(parse_add(&args("https://github.com --id gh")).is_ok());
        assert!(parse_add(&args("https://example.com --theme inconnu")).is_err());
        assert!(parse_add(&args("https://example.com --size 10x10")).is_err());
        assert!(parse_add(&args("https://example.com --name")).is_err(), "valeur manquante");
        assert!(parse_add(&args("https://example.com --bogus")).is_err());
        assert!(parse_add(&args("ftp://example.com")).is_err());
    }

    #[test]
    fn tailles() {
        assert_eq!(parse_size("1200x850"), Some((1200.0, 850.0)));
        assert_eq!(parse_size("1200X850"), Some((1200.0, 850.0)));
        assert_eq!(parse_size("1200"), None);
        assert_eq!(parse_size("axb"), None);
    }
}
