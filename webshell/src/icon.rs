//! Icône d'une app : celle que le site publie lui-même (`<link rel="icon">`,
//! `apple-touch-icon`, manifeste web), récupérée une fois puis gardée dans
//! `~/.local/share/webapps-rs/icons/<id>.png`. Aucun logo de site n'est livré
//! avec le projet ; en attendant (ou hors ligne), une icône neutre sert de repli.
//!
//! Le téléchargement passe par libsoup et le décodage par gdk-pixbuf, déjà liés
//! pour WebKitGTK : PNG, ICO, JPEG, et SVG/WebP si leurs chargeurs sont installés.

use std::path::{Path, PathBuf};

use gtk::gdk_pixbuf::prelude::*;
use gtk::gdk_pixbuf::{InterpType, PixbufLoader};
use soup::prelude::*;

/// Icône neutre livrée avec le socle.
pub const NEUTRAL: &[u8] = include_bytes!("../assets/webapp.png");

const UA: &str =
    "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Safari/605.1.15";
const MAX_BYTES: usize = 4 * 1024 * 1024;
/// Côté de l'icône enregistrée, en pixels.
const SIZE: i32 = 256;
/// En dessous, l'icône neutre est plus lisible qu'un favicon agrandi.
const MIN_SIZE: i32 = 32;
const MAX_TRIES: usize = 6;

pub fn icons_dir() -> PathBuf {
    crate::config::data_root().join("icons")
}

pub fn path(id: &str) -> PathBuf {
    icons_dir().join(format!("{id}.png"))
}

/// Vrai tant que l'icône du site n'a pas été récupérée (fichier absent ou neutre).
pub fn is_placeholder(id: &str) -> bool {
    std::fs::read(path(id)).map(|b| b == NEUTRAL).unwrap_or(true)
}

/// Chemin d'une icône utilisable tout de suite : si rien n'est en cache, y
/// écrit l'icône intégrée à l'app, ou l'icône neutre.
pub fn ensure(id: &str, embedded: Option<&[u8]>) -> PathBuf {
    let p = path(id);
    if !p.is_file() {
        let _ = std::fs::create_dir_all(icons_dir());
        let _ = std::fs::write(&p, embedded.unwrap_or(NEUTRAL));
    }
    p
}

// ------------------------------------------------------------------ analyse

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Candidate {
    pub url: String,
    /// Plus c'est haut, plus l'icône convient (≈ largeur en pixels).
    pub score: u32,
}

/// `scheme://hôte[:port]` d'une URL absolue.
fn origin(url: &str) -> Option<&str> {
    let start = url.find("://")? + 3;
    let end = url[start..].find(['/', '?', '#']).map_or(url.len(), |i| start + i);
    (end > start).then(|| &url[..end])
}

/// Résout `href` par rapport à l'URL `base` de la page.
pub(crate) fn join(base: &str, href: &str) -> Option<String> {
    let href = href.trim();
    if href.is_empty() || href.starts_with('#') {
        return None;
    }
    if href.starts_with("https://") || href.starts_with("http://") {
        return Some(href.to_string());
    }
    if let Some(rest) = href.strip_prefix("//") {
        let scheme = &base[..base.find("://")?];
        return Some(format!("{scheme}://{rest}"));
    }
    if href.contains(':') && !href.starts_with('/') && href.split(':').next().is_some_and(|s| !s.contains('/')) {
        return None; // data:, javascript:, etc.
    }
    let origin = origin(base)?;
    if href.starts_with('/') {
        return Some(format!("{origin}{href}"));
    }
    // chemin relatif au dossier de la page
    let path = &base[origin.len()..];
    let path = path.split(['?', '#']).next().unwrap_or("");
    let dir = path.rfind('/').map_or("", |i| &path[..i]);
    let mut segments: Vec<&str> = dir.split('/').filter(|s| !s.is_empty()).collect();
    let (href_path, tail) = match href.find(['?', '#']) {
        Some(i) => href.split_at(i),
        None => (href, ""),
    };
    for seg in href_path.split('/') {
        match seg {
            "." | "" => {}
            ".." => {
                segments.pop();
            }
            s => segments.push(s),
        }
    }
    Some(format!("{origin}/{}{tail}", segments.join("/")))
}

/// Attributs d'une balise (`rel="icon" href=x`), noms en minuscules.
fn attributes(tag: &str) -> Vec<(String, String)> {
    let b = tag.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        while i < b.len() && (b[i].is_ascii_whitespace() || b[i] == b'/') {
            i += 1;
        }
        let start = i;
        while i < b.len() && !b[i].is_ascii_whitespace() && b[i] != b'=' && b[i] != b'/' {
            i += 1;
        }
        if i == start {
            i += 1;
            continue;
        }
        let name = tag[start..i].to_ascii_lowercase();
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        let mut value = String::new();
        if i < b.len() && b[i] == b'=' {
            i += 1;
            while i < b.len() && b[i].is_ascii_whitespace() {
                i += 1;
            }
            if i < b.len() && (b[i] == b'"' || b[i] == b'\'') {
                let quote = b[i];
                i += 1;
                let vstart = i;
                while i < b.len() && b[i] != quote {
                    i += 1;
                }
                value = tag[vstart..i].to_string();
                i += 1;
            } else {
                let vstart = i;
                while i < b.len() && !b[i].is_ascii_whitespace() {
                    i += 1;
                }
                value = tag[vstart..i].to_string();
            }
        }
        out.push((name, value.replace("&amp;", "&")));
    }
    out
}

/// Contenu des balises `<link …>` d'un document HTML (sans le `<link` ni le `>`).
fn link_tags(html: &str) -> Vec<&str> {
    let lower = html.to_ascii_lowercase();
    let lb = lower.as_bytes();
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = lower[from..].find("<link") {
        let start = from + i + 5;
        from = start;
        if !lb.get(start).is_some_and(|c| c.is_ascii_whitespace() || *c == b'/') {
            continue;
        }
        // fin de balise : premier « > » hors guillemets
        let mut quote = 0u8;
        let mut end = None;
        for (k, c) in lb[start..].iter().enumerate() {
            match (quote, *c) {
                (0, b'"' | b'\'') => quote = *c,
                (q, c) if q != 0 && q == c => quote = 0,
                (0, b'>') => {
                    end = Some(start + k);
                    break;
                }
                _ => {}
            }
        }
        let Some(end) = end else { break };
        out.push(&html[start..end]);
        from = end;
    }
    out
}

/// Plus grande largeur d'un attribut `sizes` (« 32x32 192x192 »).
fn largest_size(sizes: &str) -> Option<u32> {
    sizes
        .split_ascii_whitespace()
        .filter_map(|s| s.to_ascii_lowercase().split_once('x').and_then(|(w, _)| w.parse::<u32>().ok()))
        .max()
}

fn score(rel: &str, sizes: &str, kind: &str, href: &str) -> Option<u32> {
    let rel: Vec<String> = rel.split_ascii_whitespace().map(str::to_ascii_lowercase).collect();
    let has = |t: &str| rel.iter().any(|r| r == t);
    if has("mask-icon") {
        return None; // silhouette monochrome
    }
    let apple = has("apple-touch-icon") || has("apple-touch-icon-precomposed");
    if !apple && !has("icon") && !has("fluid-icon") {
        return None;
    }
    let path = href.split(['?', '#']).next().unwrap_or(href).to_ascii_lowercase();
    let svg = kind.eq_ignore_ascii_case("image/svg+xml") || path.ends_with(".svg");
    let base = if let Some(w) = largest_size(sizes) {
        w
    } else if has("fluid-icon") {
        512
    } else if apple {
        180
    } else if svg {
        // Net à toute taille, mais souvent une silhouette pensée pour un onglet :
        // les icônes d'application (apple-touch, manifeste) passent devant.
        150
    } else if path.ends_with(".ico") {
        48
    } else {
        64
    };
    Some(base.min(1024))
}

/// Icônes annoncées par la page, de la meilleure à la moins bonne, et l'URL
/// de son manifeste web s'il y en a un.
pub(crate) fn parse_links(html: &str, base: &str) -> (Vec<Candidate>, Option<String>) {
    let mut found = Vec::new();
    let mut manifest = None;
    for tag in link_tags(html) {
        let attrs = attributes(tag);
        let get = |name: &str| attrs.iter().find(|(n, _)| n == name).map(|(_, v)| v.as_str()).unwrap_or("");
        let (rel, href) = (get("rel"), get("href"));
        if rel.split_ascii_whitespace().any(|r| r.eq_ignore_ascii_case("manifest")) {
            manifest = manifest.or_else(|| join(base, href));
            continue;
        }
        if let Some(score) = score(rel, get("sizes"), get("type"), href)
            && let Some(url) = join(base, href)
        {
            found.push(Candidate { url, score });
        }
    }
    found.sort_by_key(|c| std::cmp::Reverse(c.score));
    (found, manifest)
}

/// Icônes d'un manifeste web (`{"icons":[{"src","sizes","purpose"}]}`).
pub(crate) fn parse_manifest(json: &str, manifest_url: &str) -> Vec<Candidate> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return Vec::new() };
    let text = |x: &serde_json::Value, k: &str| x.get(k).and_then(|s| s.as_str()).unwrap_or("").to_string();
    v.get("icons")
        .and_then(|i| i.as_array())
        .into_iter()
        .flatten()
        .filter_map(|icon| {
            let purpose = text(icon, "purpose");
            if purpose.split_ascii_whitespace().all(|p| p == "monochrome") && !purpose.is_empty() {
                return None;
            }
            let url = join(manifest_url, &text(icon, "src"))?;
            Some(Candidate { url, score: largest_size(&text(icon, "sizes")).unwrap_or(96).min(1024) })
        })
        .collect()
}

// ------------------------------------------------------------------ réseau, image

fn get(session: &soup::Session, url: &str) -> Option<(Vec<u8>, String)> {
    let msg = soup::Message::new("GET", url).ok()?;
    let bytes = session.send_and_read(&msg, None::<&gtk::gio::Cancellable>).ok()?;
    if msg.status() != soup::Status::Ok || bytes.len() > MAX_BYTES {
        return None;
    }
    // adresse après redirections : c'est elle qui sert de base aux liens relatifs
    let final_url = msg.uri().map(|u| u.to_str().to_string()).unwrap_or_else(|| url.to_string());
    Some((bytes.to_vec(), final_url))
}

/// Décode une image quelconque et la rend en PNG de `SIZE` pixels au plus.
pub(crate) fn to_png(bytes: &[u8]) -> Option<Vec<u8>> {
    let loader = PixbufLoader::new();
    // Une image vectorielle est rendue directement à la bonne taille.
    loader.connect_size_prepared(|l, w, h| {
        let vector = l.format().and_then(|f| f.name()).is_some_and(|n| n == "svg");
        if vector && w > 0 && h > 0 {
            let k = SIZE as f64 / w.max(h) as f64;
            l.set_size((w as f64 * k).round() as i32, (h as f64 * k).round() as i32);
        }
    });
    let written = loader.write(bytes);
    let closed = loader.close();
    written.ok()?;
    closed.ok()?;
    let mut pixbuf = loader.pixbuf()?;
    let (w, h) = (pixbuf.width(), pixbuf.height());
    if w < MIN_SIZE || h < MIN_SIZE {
        return None;
    }
    if w.max(h) > SIZE {
        let k = SIZE as f64 / w.max(h) as f64;
        let (nw, nh) = (((w as f64 * k).round() as i32).max(1), ((h as f64 * k).round() as i32).max(1));
        pixbuf = pixbuf.scale_simple(nw, nh, InterpType::Bilinear)?;
    }
    pixbuf.save_to_bufferv("png", &[]).ok()
}

fn store(id: &str, png: &[u8]) -> anyhow::Result<PathBuf> {
    let p = path(id);
    std::fs::create_dir_all(icons_dir())?;
    let tmp = p.with_extension("png.tmp");
    std::fs::write(&tmp, png)?;
    std::fs::rename(&tmp, &p)?;
    Ok(p)
}

/// Récupère l'icône du site `home` et la met en cache. Bloquant (réseau) : à
/// appeler depuis une commande, ou par `fetch_in_background`.
pub fn fetch(id: &str, home: &str) -> anyhow::Result<PathBuf> {
    let session = soup::Session::new();
    session.set_user_agent(UA);
    session.set_timeout(10);

    let mut candidates = Vec::new();
    let mut base = home.to_string();
    if let Some((body, final_url)) = get(&session, home) {
        base = final_url;
        let html = String::from_utf8_lossy(&body);
        let (links, manifest) = parse_links(&html, &base);
        candidates.extend(links);
        if let Some(url) = manifest
            && let Some((body, manifest_url)) = get(&session, &url)
        {
            candidates.extend(parse_manifest(&String::from_utf8_lossy(&body), &manifest_url));
        }
    }
    candidates.sort_by_key(|c| std::cmp::Reverse(c.score));
    let mut urls: Vec<String> = candidates.into_iter().map(|c| c.url).take(MAX_TRIES).collect();
    for fallback in ["/apple-touch-icon.png", "/favicon.ico"] {
        if let Some(url) = join(&base, fallback) {
            urls.push(url);
        }
    }
    urls.dedup();
    for url in &urls {
        if let Some((bytes, _)) = get(&session, url)
            && let Some(png) = to_png(&bytes)
        {
            return store(id, &png);
        }
    }
    anyhow::bail!("no usable icon found at {home}")
}

/// Remplace l'icône par une image choisie par l'utilisateur (PNG, JPEG, ICO, SVG…).
pub fn set_from_file(id: &str, file: &Path) -> anyhow::Result<PathBuf> {
    let bytes = std::fs::read(file).map_err(|e| anyhow::anyhow!("{}: {e}", file.display()))?;
    let png = to_png(&bytes).ok_or_else(|| anyhow::anyhow!("{}: not a readable image", file.display()))?;
    store(id, &png)
}

/// Premier lancement : va chercher l'icône sans retarder l'ouverture de la
/// fenêtre. Le fil a son propre contexte GLib, la boucle GTK n'est pas touchée.
pub(crate) fn fetch_in_background(id: &'static str, home: &'static str) {
    std::thread::spawn(move || {
        let ctx = gtk::glib::MainContext::new();
        let _ = ctx.with_thread_default(|| {
            if let Err(e) = fetch(id, home) {
                eprintln!("{id}: {e}");
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jointure_d_urls() {
        let base = "https://www.example.com/app/page.html?x=1";
        assert_eq!(join(base, "https://cdn.example.net/i.png").unwrap(), "https://cdn.example.net/i.png");
        assert_eq!(join(base, "//cdn.example.net/i.png").unwrap(), "https://cdn.example.net/i.png");
        assert_eq!(join(base, "/favicon.ico").unwrap(), "https://www.example.com/favicon.ico");
        assert_eq!(join(base, "icons/a.png?v=2").unwrap(), "https://www.example.com/app/icons/a.png?v=2");
        assert_eq!(join(base, "../a.png").unwrap(), "https://www.example.com/a.png");
        assert_eq!(join(base, "./a.png").unwrap(), "https://www.example.com/app/a.png");
        assert_eq!(join("https://example.com", "a.png").unwrap(), "https://example.com/a.png");
        assert_eq!(join(base, "data:image/png;base64,AAAA"), None);
        assert_eq!(join(base, ""), None);
    }

    #[test]
    fn liens_d_icones_tries() {
        let html = r##"<!doctype html><html><head>
            <LINK REL="shortcut icon" href="/favicon.ico">
            <link rel=icon type=image/png sizes=32x32 href=/favicon-32.png>
            <link rel="icon" type="image/svg+xml" href="/icon.svg">
            <link rel="apple-touch-icon" sizes="180x180" href="https://cdn.example.net/touch.png?a=1&amp;b=2">
            <link rel="mask-icon" href="/mask.svg" color="#000">
            <link rel="stylesheet" href="/a.css">
            <link href='/site.webmanifest' rel='manifest'>
            <linked-thing rel="icon" href="/non.png">
            </head><body title="a > b"></body></html>"##;
        let (icons, manifest) = parse_links(html, "https://www.example.com/");
        let urls: Vec<&str> = icons.iter().map(|c| c.url.as_str()).collect();
        assert_eq!(
            urls,
            [
                "https://cdn.example.net/touch.png?a=1&b=2",
                "https://www.example.com/icon.svg",
                "https://www.example.com/favicon.ico",
                "https://www.example.com/favicon-32.png",
            ]
        );
        assert_eq!(icons[0].score, 180);
        assert_eq!(manifest.as_deref(), Some("https://www.example.com/site.webmanifest"));
    }

    #[test]
    fn icones_du_manifeste() {
        let json = r#"{"name":"X","icons":[
            {"src":"icons/192.png","sizes":"192x192","type":"image/png"},
            {"src":"/icons/512.png","sizes":"512x512","purpose":"any maskable"},
            {"src":"/icons/mono.svg","sizes":"any","purpose":"monochrome"}]}"#;
        let icons = parse_manifest(json, "https://example.com/static/site.webmanifest");
        assert_eq!(
            icons,
            [
                Candidate { url: "https://example.com/static/icons/192.png".into(), score: 192 },
                Candidate { url: "https://example.com/icons/512.png".into(), score: 512 },
            ]
        );
        assert!(parse_manifest("pas du json", "https://example.com/m.json").is_empty());
    }

    #[test]
    fn conversion_en_png() {
        // l'icône neutre (256 px) passe telle quelle ; des octets quelconques sont refusés
        let png = to_png(NEUTRAL).expect("PNG lisible");
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert!(to_png(b"pas une image").is_none());
        assert!(to_png(&[]).is_none());
    }
}
