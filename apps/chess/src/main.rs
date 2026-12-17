//! Chess.com dans sa propre fenêtre native.

fn main() {
    webshell::run(webshell::AppSpec {
        id: "chess",
        name: "Chess.com",
        bus_name: "fr.piwi.webapps.Chess",
        home: "https://www.chess.com/home",
        // chess.com + ses CDN ; la connexion Google/Apple reste dans la fenêtre.
        hosts: &["chess.com", "chesscomfiles.com", "accounts.google.com", "appleid.apple.com"],
        cookie_domains: &["chess.com"],
        search_url: Some("https://www.chess.com/search?query={q}"),
        icon_png: None,
        css: Some(include_str!("chess.css")),
        js: None,
        tray: false,
        user_agent: None,
        size: (1400.0, 950.0),
    });
}
