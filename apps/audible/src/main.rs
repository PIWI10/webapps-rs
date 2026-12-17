//! Audible — remplace la web app Chromium « Audible ». Icône tray : la lecture continue fenêtre fermée.
//! Thème « glass » sombre (glass.css + audible.js : pochette floutée en fond, bibliothèque en
//! grille de cartes, en-tête en pilule).

fn main() {
    webshell::run(webshell::AppSpec {
        id: "audible",
        name: "Audible",
        bus_name: "fr.piwi.webapps.Audible",
        home: "https://www.audible.fr/",
        hosts: &["audible.fr", "audible.com", "amazon.fr", "amazon.com"],
        cookie_domains: &["audible.fr", "audible.com", "amazon.fr", "amazon.com"],
        search_url: Some("https://www.audible.fr/search?keywords={q}"),
        icon_png: None,
        css: Some(include_str!("glass.css")),
        js: Some(include_str!("audible.js")),
        tray: true,
        media: false,
        webkit_dir: None,
        user_agent: None,
        size: (1200.0, 900.0),
    });
}
