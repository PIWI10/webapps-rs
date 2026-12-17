//! Best GitHub Repos (bestgithubrepositories.com) — les meilleurs dépôts GitHub,
//! choisis chaque jour. Les liens vers github.com s'ouvrent dans le navigateur
//! (ou dans github-rs si c'est l'appli par défaut des liens GitHub).

fn main() {
    webshell::run(webshell::AppSpec {
        id: "bestgh",
        name: "Best GitHub Repos",
        bus_name: "fr.piwi.webapps.BestGH",
        home: "https://bestgithubrepositories.com/",
        hosts: &["bestgithubrepositories.com"],
        cookie_domains: &["bestgithubrepositories.com"],
        search_url: Some("https://bestgithubrepositories.com/search?q={q}"),
        icon_png: None,
        css: None,
        js: None,
        tray: false,
        media: false,
        webkit_dir: None,
        user_agent: None,
        size: (1240.0, 900.0),
    });
}
