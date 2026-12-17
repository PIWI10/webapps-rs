//! GitHub — remplace la web app Chromium « GitHub ».

fn main() {
    webshell::run(webshell::AppSpec {
        id: "github",
        name: "GitHub",
        bus_name: "fr.piwi.webapps.GitHub",
        home: "https://github.com/",
        hosts: &["github.com", "githubusercontent.com", "githubassets.com"],
        cookie_domains: &["github.com"],
        search_url: Some("https://github.com/search?q={q}&type=repositories"),
        icon_png: None,
        css: None,
        js: None,
        tray: false,
        media: false,
        webkit_dir: None,
        user_agent: None,
        size: (1300.0, 900.0),
    });
}
