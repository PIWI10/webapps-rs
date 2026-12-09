//! Dolibarr dans une fenêtre native, pour n'importe quelle instance : l'adresse
//! vient de `~/.config/webapps-rs/apps/dolibarr.json`, écrite par
//! `dolibarr-rs set-url https://erp.example.com`.
//!
//! Thème « glass » neutre par-dessus le thème eldy, sans rien retirer des
//! fonctions (`webshell/src/themes/dolibarr.{css,js}`) : rail de modules,
//! panneau contextuel, cartes, barre de commande et recherche globale, filtres
//! repliables, actions sous le bandeau des fiches, aperçu PDF.

use webshell::config::{self, AppConfig};
use webshell::i18n::tr;

const ID: &str = "dolibarr";
const BIN: &str = "dolibarr-rs";

fn setup_help() -> String {
    if webshell::i18n::french() {
        format!(
            "Réglage :   {BIN} set-url URL [--name NOM]   (adresse de ton Dolibarr, une fois)\n\
             \x20           fichier : {}\n",
            config::path(ID).display()
        )
    } else {
        format!(
            "Setup:    {BIN} set-url URL [--name NAME]   (address of your Dolibarr, once)\n\
             \x20         file: {}\n",
            config::path(ID).display()
        )
    }
}

/// `dolibarr-rs set-url URL [--name NOM]` : écrit la configuration.
fn set_url(args: &[String]) -> i32 {
    let mut url = None;
    let mut name = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--name" => {
                name = args.get(i + 1).cloned();
                i += 1;
            }
            a if url.is_none() && !a.starts_with("--") => url = Some(a.to_string()),
            other => {
                eprintln!("{BIN}: {} : {other}\n\n{}", tr("unexpected argument", "argument inattendu"), setup_help());
                return 2;
            }
        }
        i += 1;
    }
    let Some(url) = url else {
        eprint!("{}", setup_help());
        return 2;
    };
    let url = if url.contains("://") { url } else { format!("https://{url}") };
    let base = url.trim_end_matches('/').to_string();
    // on garde les réglages déjà faits à la main (domaines, taille, tray…)
    let mut cfg = match AppConfig::load(ID) {
        Ok(Some(existing)) => existing,
        _ => AppConfig { name: "Dolibarr".into(), width: 1500.0, height: 950.0, ..Default::default() },
    };
    cfg.id = ID.into();
    cfg.url = format!("{base}/");
    // recherche dans les tiers (paramètre search_all des listes, Dolibarr ≥ 19)
    cfg.search = Some(format!("{base}/societe/list.php?search_all={{q}}"));
    cfg.theme = Some("dolibarr".into());
    if let Some(name) = name {
        cfg.name = name;
    }
    match cfg.save() {
        Ok(file) => {
            println!("{} {}", tr("Saved:", "Enregistré :"), file.display());
            0
        }
        Err(e) => {
            eprintln!("{BIN}: {e}");
            1
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "set-url") {
        std::process::exit(set_url(&args[1..]));
    }
    let help = args.iter().any(|a| matches!(a.as_str(), "-h" | "--help" | "help"));
    match AppConfig::load(ID) {
        Ok(Some(mut cfg)) => {
            if help {
                println!("{}", setup_help());
            }
            cfg.theme.get_or_insert_with(|| "dolibarr".into());
            webshell::run_with(cfg.into_spec(), args, BIN);
        }
        Ok(None) => {
            let msg = tr(
                "No Dolibarr address configured yet. Run once: dolibarr-rs set-url https://your-dolibarr.example",
                "Aucune adresse Dolibarr réglée. À faire une fois : dolibarr-rs set-url https://ton-dolibarr.example",
            );
            eprintln!("{BIN}: {msg}\n\n{}", setup_help());
            if !help && !std::io::IsTerminal::is_terminal(&std::io::stderr()) {
                // lancé depuis un lanceur : personne ne lit stderr
                webshell::notify("Dolibarr", msg);
            }
            std::process::exit(if help { 0 } else { 2 });
        }
        Err(e) => {
            eprintln!("{BIN}: {e}");
            webshell::notify("Dolibarr", &e.to_string());
            std::process::exit(1);
        }
    }
}
