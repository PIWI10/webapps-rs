//! Reddit — remplace la web app Chromium « Reddit ».

fn main() {
    webshell::run(webshell::AppSpec {
        id: "reddit",
        name: "Reddit",
        bus_name: "fr.piwi.webapps.Reddit",
        home: "https://www.reddit.com/",
        hosts: &["reddit.com", "redd.it", "redditmedia.com", "reddithelp.com"],
        cookie_domains: &["reddit.com"],
        search_url: Some("https://www.reddit.com/search/?q={q}"),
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
