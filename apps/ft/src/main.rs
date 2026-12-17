//! Financial Times — remplace la web app Chromium « FT ».

fn main() {
    webshell::run(webshell::AppSpec {
        id: "ft",
        name: "FT",
        bus_name: "fr.piwi.webapps.FT",
        home: "https://www.ft.com/",
        hosts: &["ft.com"],
        cookie_domains: &["ft.com"],
        search_url: Some("https://www.ft.com/search?q={q}"),
        icon_png: None,
        css: None,
        js: None,
        tray: false,
        media: false,
        webkit_dir: None,
        user_agent: None,
        size: (1200.0, 900.0),
    });
}
