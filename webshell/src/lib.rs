//! webshell : socle de web apps natives (Rust + WebKitGTK), une fenêtre légère
//! par site à la place d'un `chromium --app=URL`.
//!
//! Une app est soit un petit binaire qui décrit son site dans un `AppSpec` et
//! appelle `webshell::run` (GitHub, Reddit, Audible, FT…), soit un simple
//! fichier de configuration lu par le binaire générique `webapp-rs` (module
//! `config`). Le socle apporte : fenêtre et profil WebKit dédiés, reprise de la
//! session d'un navigateur Chromium, instance unique pilotable (D-Bus + CLI),
//! notifications natives, liens externes dans le navigateur ou dans l'app sœur,
//! téléchargements, zoom persistant, raccourcis de navigation, CSS/JS propres
//! au site, icône récupérée du site, icône tray optionnelle.

mod chromium;
pub mod config;
pub mod desktop;
pub mod i18n;
pub mod icon;
mod media;
mod opfill;
mod registry;
pub mod themes;
mod tray;

pub use registry::find_bin;

/// Version du socle (et des binaires du workspace).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::StreamExt as _;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tao::dpi::LogicalSize;
use tao::event::{Event, WindowEvent};
use tao::event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy};
use tao::platform::unix::WindowExtUnix;
use tao::window::WindowBuilder;
use tokio::sync::{mpsc, oneshot};
use webkit2gtk::glib::Cast;
use webkit2gtk::{
    NavigationPolicyDecision, NavigationPolicyDecisionExt, NotificationExt, NotificationPermissionRequest,
    PermissionRequestExt, PolicyDecisionExt, PolicyDecisionType, URIRequestExt, UserContentInjectedFrames,
    UserContentManagerExt, UserStyleLevel, UserStyleSheet, WebViewExt,
};
use wry::{NewWindowResponse, WebContext, WebViewBuilder, WebViewBuilderExtUnix, WebViewExtUnix};
use zbus::{Connection, fdo, interface};

use i18n::tr;

const SHELL_JS: &str = include_str!("shell.js");

/// Remplissage d'un formulaire de connexion (champ identifiant + mot de passe
/// visibles), avec les événements input/change attendus par les frameworks.
const FILL_JS: &str = r#"(() => {
  const d = __DATA__;
  const vis = (el) => el && !el.disabled && !el.readOnly && el.getClientRects().length > 0
    && getComputedStyle(el).visibility !== "hidden";
  const setv = (el, v) => {
    const desc = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value");
    el.focus();
    desc.set.call(el, v);
    el.dispatchEvent(new Event("input", { bubbles: true }));
    el.dispatchEvent(new Event("change", { bubbles: true }));
  };
  const pw = [...document.querySelectorAll('input[type="password"]')].find(vis);
  const scope = (pw && pw.form) || document;
  const sel = 'input[autocomplete="username"], input[type="email"], input[name="login"], input[name*="user" i], input[id*="user" i], input[name*="email" i], input[id*="login" i], input[type="text"]';
  const user = [...scope.querySelectorAll(sel)].find(vis);
  if (user && d.username) setv(user, d.username);
  if (pw && d.password) setv(pw, d.password);
})();"#;
const IFACE: &str = "fr.piwi.WebApp";
const OBJ_PATH: &str = "/fr/piwi/WebApp";

/// Description d'une web app.
pub struct AppSpec {
    /// Identifiant court (profil, réglages) : « github ».
    pub id: &'static str,
    /// Nom affiché : « GitHub ».
    pub name: &'static str,
    /// Nom de bus D-Bus de l'instance : « fr.piwi.webapps.GitHub ».
    pub bus_name: &'static str,
    /// Page d'accueil.
    pub home: &'static str,
    /// Domaines gardés dans l'app (suffixes) ; un clic vers ailleurs part dans le navigateur.
    pub hosts: &'static [&'static str],
    /// Domaines dont la session est reprise du profil Chromium (suffixes).
    pub cookie_domains: &'static [&'static str],
    /// Recherche sur le site : « {q} » est remplacé par la requête encodée.
    pub search_url: Option<&'static str>,
    /// Icône PNG intégrée (notifications, tray). `None` : l'icône que publie
    /// le site est récupérée au premier lancement puis gardée en cache.
    pub icon_png: Option<&'static [u8]>,
    /// CSS propre au site (feuille « user »).
    pub css: Option<&'static str>,
    /// JS propre au site (cadre principal, début du document).
    pub js: Option<&'static str>,
    /// Icône tray + fermeture vers le tray.
    pub tray: bool,
    /// Micro, caméra, partage d'écran et appels WebRTC autorisés pour le site (WebRTC activé,
    /// transformations de trames comprises : il en faut pour les appels chiffrés de Discord).
    pub media: bool,
    /// Dossier `lib` d'un autre WebKitGTK (ex. compilé avec libwebrtc). L'app se relance une fois
    /// avec ce dossier en tête de `LD_LIBRARY_PATH` ; les autres apps gardent celui du système.
    pub webkit_dir: Option<&'static str>,
    pub user_agent: Option<&'static str>,
    /// Taille de fenêtre par défaut.
    pub size: (f64, f64),
}

// ------------------------------------------------------------------ réglages

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Settings {
    width: f64,
    height: f64,
    maximized: bool,
    zoom: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { width: 1200.0, height: 800.0, maximized: false, zoom: 1.0 }
    }
}

impl Settings {
    fn path(id: &str) -> PathBuf {
        config::config_root().join(format!("{id}.json"))
    }
    fn load(spec: &AppSpec) -> Self {
        std::fs::read_to_string(Self::path(spec.id))
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or(Settings { width: spec.size.0, height: spec.size.1, ..Default::default() })
    }
    /// Relit le fichier et ne met à jour que les champs touchés par `f`.
    fn update(id: &str, f: impl FnOnce(&mut Settings)) {
        let path = Self::path(id);
        let mut s: Settings =
            std::fs::read_to_string(&path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        f(&mut s);
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        if let Ok(json) = serde_json::to_string_pretty(&s) {
            let tmp = path.with_extension("json.tmp");
            if std::fs::write(&tmp, json).is_ok() {
                let _ = std::fs::rename(tmp, path);
            }
        }
    }
}

// ------------------------------------------------------------------ événements

#[derive(Debug)]
pub(crate) enum Ev {
    Show,
    Hide,
    Toggle,
    Quit,
    Reload,
    Open(String),
    Zoom(i32),
    Title(String),
    /// Reprendre la session d'un navigateur (`None` : le premier qui en a une).
    ImportSession(Option<String>),
    JsCall {
        id: u64,
        body: String,
    },
    Css(Option<String>),
    /// Ctrl+Maj+L : demander au gestionnaire de mots de passe les identifiants du site affiché.
    OpFill,
    /// Réponse du programme d'aide pour l'URL demandée (JSON {username,password} ou erreur).
    OpFilled {
        url: String,
        result: Result<String, String>,
    },
}

type Pending = Mutex<HashMap<u64, oneshot::Sender<Result<Value, String>>>>;

pub(crate) struct Shared {
    /// `None` tant que la boucle GTK n'existe pas : l'objet D-Bus est publié
    /// avant le nom de bus (un appel reçu trop tôt resterait sans réponse), et
    /// les événements arrivés d'ici là attendent dans `early`.
    proxy: Mutex<Option<EventLoopProxy<Ev>>>,
    early: Mutex<Vec<Ev>>,
    pending: Pending,
    next_id: AtomicU64,
    debug: bool,
    /// Un programme d'aide de remplissage est installé (pastille, Ctrl+Maj+L).
    fill: bool,
    search_url: Option<&'static str>,
    pub(crate) name: &'static str,
}

impl Shared {
    pub(crate) fn send(&self, ev: Ev) {
        let Ok(proxy) = self.proxy.lock() else { return };
        match proxy.as_ref() {
            Some(p) => {
                let _ = p.send_event(ev);
            }
            None => {
                if let Ok(mut early) = self.early.lock() {
                    early.push(ev);
                }
            }
        }
    }
    /// Branche la boucle d'événements et lui remet ce qui attendait.
    fn attach(&self, proxy: EventLoopProxy<Ev>) {
        let Ok(mut slot) = self.proxy.lock() else { return };
        let waiting = self.early.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default();
        for ev in waiting {
            let _ = proxy.send_event(ev);
        }
        *slot = Some(proxy);
    }
    fn resolve(&self, id: u64, r: Result<Value, String>) {
        if let Some(tx) = self.pending.lock().ok().and_then(|mut m| m.remove(&id)) {
            let _ = tx.send(r);
        }
    }
    async fn call_js(&self, body: String) -> anyhow::Result<Value> {
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let (tx, rx) = oneshot::channel();
        self.pending.lock().unwrap().insert(id, tx);
        self.send(Ev::JsCall { id, body });
        let r = tokio::time::timeout(Duration::from_secs(20), rx).await;
        self.pending.lock().unwrap().remove(&id);
        match r {
            Ok(Ok(Ok(v))) => Ok(v),
            Ok(Ok(Err(e))) => anyhow::bail!("{e}"),
            _ => anyhow::bail!("{}", tr("no answer from the page", "pas de réponse de la page")),
        }
    }
    fn search_target(&self, q: &str) -> Option<String> {
        Some(self.search_url?.replace("{q}", &encode_query(q)))
    }
}

fn encode_query(q: &str) -> String {
    let mut out = String::new();
    for b in q.trim().bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

// ------------------------------------------------------------------ D-Bus

struct Control {
    s: Arc<Shared>,
}

#[interface(name = "fr.piwi.WebApp")]
impl Control {
    fn show(&self) {
        self.s.send(Ev::Show);
    }
    fn hide(&self) {
        self.s.send(Ev::Hide);
    }
    fn toggle(&self) {
        self.s.send(Ev::Toggle);
    }
    fn quit(&self) {
        // L'arrêt est demandé juste après le retour de la méthode : la réponse a
        // le temps de partir, sinon l'appelant verrait parfois la connexion se
        // fermer avant de l'avoir reçue.
        let s = self.s.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(100)).await;
            s.send(Ev::Quit);
        });
    }
    fn reload(&self) {
        self.s.send(Ev::Reload);
    }
    /// URL complète ou chemin du site.
    fn open(&self, target: String) {
        self.s.send(Ev::Open(target));
        self.s.send(Ev::Show);
    }
    fn search(&self, query: String) -> fdo::Result<()> {
        let url = self.s.search_target(&query).ok_or_else(|| {
            fdo::Error::NotSupported(tr("no search for this site", "pas de recherche pour ce site").into())
        })?;
        self.s.send(Ev::Open(url));
        self.s.send(Ev::Show);
        Ok(())
    }
    async fn url(&self) -> fdo::Result<String> {
        self.s
            .call_js("return location.href;".into())
            .await
            .map(|v| v.as_str().unwrap_or_default().to_string())
            .map_err(|e| fdo::Error::Failed(e.to_string()))
    }
    fn import_session(&self) {
        self.s.send(Ev::ImportSession(None));
    }
    /// `browser` : chromium, chrome ou brave.
    fn import_session_from(&self, browser: String) -> fdo::Result<()> {
        if chromium::Browser::by_id(&browser).is_none() {
            return Err(fdo::Error::InvalidArgs(format!("{browser}: chromium | chrome | brave")));
        }
        self.s.send(Ev::ImportSession(Some(browser)));
        Ok(())
    }
    async fn eval(&self, js: String) -> fdo::Result<String> {
        if !self.s.debug {
            return Err(fdo::Error::AccessDenied(
                tr(
                    "eval is disabled (start the app with WEBAPP_DEBUG=1)",
                    "eval désactivé (lancer avec WEBAPP_DEBUG=1)",
                )
                .into(),
            ));
        }
        self.s.call_js(js).await.map(|v| v.to_string()).map_err(|e| fdo::Error::Failed(e.to_string()))
    }
}

/// Notifications natives (org.freedesktop.Notifications) ; un clic sur la
/// notification ramène la fenêtre.
async fn notifier(
    conn: Connection,
    s: Arc<Shared>,
    id: &'static str,
    mut rx: mpsc::UnboundedReceiver<(String, String)>,
) {
    let ids: Arc<Mutex<HashSet<u32>>> = Arc::default();
    {
        let ids = ids.clone();
        let s = s.clone();
        let conn = conn.clone();
        tokio::spawn(async move {
            let Ok(builder) = zbus::MatchRule::builder()
                .msg_type(zbus::message::Type::Signal)
                .interface("org.freedesktop.Notifications")
                .and_then(|b| b.member("ActionInvoked"))
            else {
                return;
            };
            let Ok(mut stream) = zbus::MessageStream::for_match_rule(builder.build(), &conn, None).await else {
                return;
            };
            while let Some(Ok(msg)) = stream.next().await {
                if let Ok((id, _action)) = msg.body().deserialize::<(u32, String)>()
                    && ids.lock().map(|m| m.contains(&id)).unwrap_or(false)
                {
                    s.send(Ev::Show);
                }
            }
        });
    }
    while let Some((title, body)) = rx.recv().await {
        let icon = icon::path(id).to_string_lossy().into_owned();
        let hints: HashMap<&str, zbus::zvariant::Value> = HashMap::new();
        let actions = vec!["default", tr("Open", "Ouvrir")];
        let r = conn
            .call_method(
                Some("org.freedesktop.Notifications"),
                "/org/freedesktop/Notifications",
                Some("org.freedesktop.Notifications"),
                "Notify",
                &(s.name, 0u32, icon.as_str(), title.as_str(), body.as_str(), actions, hints, -1i32),
            )
            .await;
        if let Ok(msg) = r
            && let Ok(id) = msg.body().deserialize::<u32>()
            && let Ok(mut m) = ids.lock()
        {
            m.insert(id);
        }
    }
}

/// Notification de bureau isolée, hors de toute app lancée (par exemple pour
/// dire qu'une app n'est pas encore configurée quand elle est ouverte depuis
/// un lanceur, sans terminal pour lire le message). Sans bus de session, ne
/// fait rien.
pub fn notify(summary: &str, body: &str) {
    let Ok(rt) = tokio::runtime::Builder::new_current_thread().enable_all().build() else { return };
    rt.block_on(async {
        let Ok(conn) = Connection::session().await else { return };
        let hints: HashMap<&str, zbus::zvariant::Value> = HashMap::new();
        let actions: Vec<&str> = Vec::new();
        let _ = conn
            .call_method(
                Some("org.freedesktop.Notifications"),
                "/org/freedesktop/Notifications",
                Some("org.freedesktop.Notifications"),
                "Notify",
                &("webapps-rs", 0u32, "", summary, body, actions, hints, 10_000i32),
            )
            .await;
    });
}

// ------------------------------------------------------------------ CLI

enum Remote {
    Unit(&'static str),
    Open(String),
    Search(String),
    Url,
    Eval(String),
    Import(String),
}

/// Aide de l'app ; `bin` est la commande telle que l'utilisateur la tape
/// (« github-rs », « webapp-rs run notes »).
fn usage(spec: &AppSpec, bin: &str) -> String {
    let name = spec.name;
    if i18n::french() {
        let search = if spec.search_url.is_some() { "" } else { "   (indisponible pour ce site)" };
        format!(
            "{name} : web app native (Rust + WebKitGTK), webapps-rs {VERSION}\n\n\
             Lancement :  {bin} [--hidden] [URL]\n\
             Pilotage :   {bin} show | hide | toggle | quit | reload\n\
             \x20            {bin} open URL|/chemin\n\
             \x20            {bin} search TEXTE{search}\n\
             \x20            {bin} url                      (adresse de la page)\n\
             \x20            {bin} import-session [chromium|chrome|brave]\n\
             \x20            {bin} icon [--refresh | FICHIER] (chemin de l'icône de l'app)\n\
             \x20            {bin} eval JS                  (instance lancée avec WEBAPP_DEBUG=1)\n"
        )
    } else {
        let search = if spec.search_url.is_some() { "" } else { "   (not available for this site)" };
        format!(
            "{name}: native web app (Rust + WebKitGTK), webapps-rs {VERSION}\n\n\
             Launch:   {bin} [--hidden] [URL]\n\
             Control:  {bin} show | hide | toggle | quit | reload\n\
             \x20         {bin} open URL|/path\n\
             \x20         {bin} search TEXT{search}\n\
             \x20         {bin} url                      (address of the current page)\n\
             \x20         {bin} import-session [chromium|chrome|brave]\n\
             \x20         {bin} icon [--refresh | FILE]  (path of the app icon)\n\
             \x20         {bin} eval JS                  (instance started with WEBAPP_DEBUG=1)\n"
        )
    }
}

/// `<app> icon` : affiche le chemin de l'icône, en allant la chercher sur le
/// site si elle n'est pas encore en cache. Code de sortie du processus.
fn icon_command(spec: &AppSpec, args: &[String]) -> i32 {
    let result = match args.first().map(String::as_str) {
        Some("--refresh") => icon::fetch(spec.id, spec.home),
        Some(file) => icon::set_from_file(spec.id, std::path::Path::new(file)),
        None if spec.icon_png.is_none() && icon::is_placeholder(spec.id) => {
            // sans réseau, l'icône neutre fait l'affaire : ce n'est pas une erreur
            icon::fetch(spec.id, spec.home).or_else(|e| {
                eprintln!("{}: {e}", spec.id);
                Ok(icon::ensure(spec.id, None))
            })
        }
        None => Ok(icon::ensure(spec.id, spec.icon_png)),
    };
    match result {
        Ok(path) => {
            println!("{}", path.display());
            0
        }
        Err(e) => {
            eprintln!("{}: {e}", spec.id);
            1
        }
    }
}

// ------------------------------------------------------------------ outils

/// Hôte d'une URL http(s). Les autres schémas n'en ont pas pour le socle :
/// « mailto:nom@site.com » ne doit pas passer pour une page de site.com.
fn host_of(url: &str) -> Option<String> {
    config::host_of(url)
}

fn in_app(url: &str, hosts: &[&str]) -> bool {
    match host_of(url) {
        Some(h) => hosts.iter().any(|d| registry::host_matches(&h, d)),
        None => false,
    }
}

/// Ouvre un lien hors de l'app : dans l'app sœur installée qui gère ce site
/// (voir `registry`), sinon dans le navigateur par défaut.
fn open_external(url: &str, self_id: &str) {
    let web = url.starts_with("https://") || url.starts_with("http://");
    if !web && !url.starts_with("mailto:") && !url.starts_with("tel:") {
        return;
    }
    let mut cmd = match web.then(|| registry::command_for(url, self_id)).flatten() {
        Some((program, args)) => {
            let mut c = std::process::Command::new(program);
            c.args(args);
            c
        }
        None => std::process::Command::new("xdg-open"),
    };
    let _ = cmd
        .arg(url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

fn style_sheet(css: &str, hosts: &[&str]) -> UserStyleSheet {
    // http aussi : un service auto-hébergé sur le réseau local n'a pas toujours de TLS
    let allow: Vec<String> = hosts
        .iter()
        .flat_map(|h| ["https", "http"].map(|scheme| [format!("{scheme}://{h}/*"), format!("{scheme}://*.{h}/*")]))
        .flatten()
        .collect();
    let allow: Vec<&str> = allow.iter().map(String::as_str).collect();
    UserStyleSheet::new(css, UserContentInjectedFrames::TopFrame, UserStyleLevel::User, &allow, &[])
}

/// Convertit une cible (URL du site ou chemin « /… ») en URL à charger.
fn resolve_target(spec: &AppSpec, target: &str) -> Option<String> {
    let t = target.trim();
    if t.starts_with('/') {
        let base = spec.home.trim_end_matches('/');
        let origin = match base.find("://").and_then(|i| base[i + 3..].find('/').map(|j| i + 3 + j)) {
            Some(end) => &base[..end],
            None => base,
        };
        return Some(format!("{origin}{t}"));
    }
    (t.starts_with("https://") || t.starts_with("http://")).then(|| t.to_string())
}

fn dev_mode() -> bool {
    std::env::var("WEBAPP_DEV").as_deref() == Ok("1")
}

/// CSS de l'utilisateur : ~/.config/webapps-rs/<id>.css s'applique par-dessus
/// le CSS intégré de l'app et se recharge à chaud dès que le fichier change.
fn user_css_path(id: &str) -> PathBuf {
    config::config_root().join(format!("{id}.css"))
}

/// JS de l'utilisateur : ~/.config/webapps-rs/<id>.js, injecté dans le cadre
/// principal au début de chaque page, après le script intégré de l'app.
fn user_js_path(id: &str) -> PathBuf {
    config::config_root().join(format!("{id}.js"))
}

/// Script commun, avec la pastille de remplissage activée ou non.
fn shell_js(fill: bool) -> String {
    let title = tr(
        "Fill with the password manager (Ctrl+Shift+L)",
        "Remplir avec le gestionnaire de mots de passe (Ctrl+Maj+L)",
    );
    SHELL_JS
        .replace("\"__WS_FILL__\"", if fill { "\"1\"" } else { "\"0\"" })
        .replace("\"__WS_FILL_TITLE__\"", &serde_json::to_string(title).unwrap_or_else(|_| "\"\"".into()))
}

// ------------------------------------------------------------------ point d'entrée

/// Lance l'app (ou pilote l'instance déjà lancée) avec les arguments du processus.
pub fn run(spec: AppSpec) {
    let mut args = std::env::args();
    let bin = args.next().unwrap_or_else(|| format!("{}-rs", spec.id));
    let bin = bin.rsplit('/').next().unwrap_or(spec.id).to_string();
    run_with(spec, args.collect(), &bin);
}

/// `webkit_dir` : relance une fois le processus avec ce WebKitGTK en tête de `LD_LIBRARY_PATH`.
/// La bibliothèque est chargée au démarrage du programme : on ne peut pas en changer après.
fn reexec_with_webkit(dir: Option<&str>) {
    use std::os::unix::process::CommandExt;
    let Some(dir) = dir.map(str::trim).filter(|d| !d.is_empty()) else { return };
    if std::env::var_os("WEBAPPS_WEBKIT_REEXEC").is_some() {
        return;
    }
    let dir = match dir.strip_prefix("~/") {
        Some(rest) => dirs::home_dir().unwrap_or_default().join(rest),
        None => PathBuf::from(dir),
    };
    if !dir.join("libwebkit2gtk-4.1.so.0").exists() {
        eprintln!(
            "webapps-rs: {} {} ; {}",
            tr("no WebKitGTK in", "pas de WebKitGTK dans"),
            dir.display(),
            tr("using the system one", "celui du système est utilisé")
        );
        return;
    }
    let old = std::env::var("LD_LIBRARY_PATH").unwrap_or_default();
    let new = if old.is_empty() { dir.display().to_string() } else { format!("{}:{old}", dir.display()) };
    let mut argv = std::env::args_os();
    let arg0 = argv.next().unwrap_or_default();
    let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from(&arg0));
    let err = std::process::Command::new(exe)
        .arg0(arg0)
        .args(argv)
        .env("LD_LIBRARY_PATH", new)
        .env("WEBAPPS_WEBKIT_REEXEC", "1")
        .exec();
    eprintln!("webapps-rs: {} {err}", tr("could not restart on the other WebKitGTK:", "relance sur l'autre WebKitGTK impossible :"));
}

/// Comme `run`, avec des arguments explicites. `invocation` est la commande
/// telle que l'utilisateur la tape (pour l'aide) : « webapp-rs run notes ».
pub fn run_with(spec: AppSpec, args: Vec<String>, invocation: &str) {
    reexec_with_webkit(spec.webkit_dir);
    let mut hidden = false;
    let mut launch_url: Option<String> = None;
    let mut remote: Option<Remote> = None;
    let mut i = 0;
    while i < args.len() {
        let a = args[i].as_str();
        match a {
            "-h" | "--help" | "help" => {
                print!("{}", usage(&spec, invocation));
                return;
            }
            "-V" | "--version" => {
                println!("{} (webapps-rs {VERSION})", spec.name);
                return;
            }
            // commande locale : pas besoin d'instance ni de bus
            "icon" => std::process::exit(icon_command(&spec, &args[i + 1..])),
            "--hidden" | "--start-in-tray" => hidden = true,
            "show" => remote = Some(Remote::Unit("Show")),
            "hide" => remote = Some(Remote::Unit("Hide")),
            "toggle" => remote = Some(Remote::Unit("Toggle")),
            "quit" => remote = Some(Remote::Unit("Quit")),
            "reload" => remote = Some(Remote::Unit("Reload")),
            "import-session" => {
                remote = Some(match args.get(i + 1).filter(|b| chromium::Browser::by_id(b).is_some()) {
                    Some(browser) => {
                        i += 1;
                        Remote::Import(browser.clone())
                    }
                    None => Remote::Unit("ImportSession"),
                });
            }
            "url" => remote = Some(Remote::Url),
            "open" => {
                remote = args.get(i + 1).cloned().map(Remote::Open);
                i += 1;
            }
            "search" => {
                remote = Some(Remote::Search(args[i + 1..].join(" ")));
                i = args.len();
            }
            "eval" => {
                remote = Some(Remote::Eval(args[i + 1..].join(" ")));
                i = args.len();
            }
            s if s.starts_with("http://") || s.starts_with("https://") => launch_url = Some(s.to_string()),
            s if s.starts_with("--") => {} // options de Chromium/Omarchy ignorées
            other => {
                eprintln!(
                    "{}: {} : {other}\n\n{}",
                    spec.id,
                    tr("unknown command", "commande inconnue"),
                    usage(&spec, invocation)
                );
                std::process::exit(2);
            }
        }
        i += 1;
    }

    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("runtime tokio");
    let conn = match rt.block_on(Connection::session()) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{}: {} : {e}", spec.id, tr("no D-Bus session bus", "bus de session indisponible"));
            std::process::exit(1);
        }
    };
    // WEBAPP_DEV=1 : instance de développement à côté de l'instance normale
    // (nom de bus « .Dev », copie du profil, mode debug).
    let bus_name: &'static str =
        if dev_mode() { Box::leak(format!("{}.Dev", spec.bus_name).into_boxed_str()) } else { spec.bus_name };
    // Une commande de pilotage pur (url, eval, quit, reload…) ne lance jamais
    // l'app : elle ne demande donc pas le nom de bus. Sinon, pendant sa courte
    // vie, elle passerait pour l'instance aux yeux d'un vrai lancement fait au
    // même moment, qui lui céderait la place.
    let starts_app = matches!(
        remote,
        None | Some(Remote::Unit("Show" | "Toggle" | "Hide")) | Some(Remote::Open(_)) | Some(Remote::Search(_))
    );
    // L'objet de pilotage est publié AVANT de demander le nom : dès que le nom
    // est pris, une autre commande peut appeler, et un appel arrivé avant
    // l'objet n'aurait jamais de réponse. Si une instance tourne déjà, cet
    // objet reste simplement sans usage.
    let debug = std::env::var("WEBAPP_DEBUG").as_deref() == Ok("1") || dev_mode();
    let shared = Arc::new(Shared {
        proxy: Mutex::new(None),
        early: Mutex::new(Vec::new()),
        pending: Mutex::new(HashMap::new()),
        next_id: AtomicU64::new(1),
        debug,
        fill: starts_app && opfill::available(),
        search_url: spec.search_url,
        name: spec.name,
    });
    let owned = starts_app
        && rt.block_on(async {
            if let Err(e) = conn.object_server().at(OBJ_PATH, Control { s: shared.clone() }).await {
                eprintln!("{}: D-Bus : {e}", spec.id);
            }
            matches!(
                conn.request_name_with_flags(bus_name, zbus::fdo::RequestNameFlags::DoNotQueue.into()).await,
                Ok(zbus::fdo::RequestNameReply::PrimaryOwner)
            )
        });

    // ---------------------------------------------- instance déjà lancée (ou pilotage pur)
    if !owned {
        let r = remote.unwrap_or(match launch_url {
            Some(u) => Remote::Open(u),
            None => Remote::Unit("Show"),
        });
        // délai de garde : une instance figée ne doit pas bloquer la commande
        let res = rt.block_on(async {
            let d = Some(bus_name);
            let f = Some(IFACE);
            let call = async {
                match &r {
                    Remote::Unit(m) => conn.call_method(d, OBJ_PATH, f, *m, &()).await,
                    Remote::Open(t) => conn.call_method(d, OBJ_PATH, f, "Open", &(t,)).await,
                    Remote::Search(q) => conn.call_method(d, OBJ_PATH, f, "Search", &(q,)).await,
                    Remote::Url => conn.call_method(d, OBJ_PATH, f, "Url", &()).await,
                    Remote::Eval(js) => conn.call_method(d, OBJ_PATH, f, "Eval", &(js,)).await,
                    Remote::Import(b) => conn.call_method(d, OBJ_PATH, f, "ImportSessionFrom", &(b,)).await,
                }
            };
            tokio::time::timeout(Duration::from_secs(30), call).await
        });
        match res {
            Ok(Ok(msg)) => {
                if let Ok(s) = msg.body().deserialize::<String>()
                    && !s.is_empty()
                {
                    println!("{s}");
                }
            }
            Ok(Err(zbus::Error::MethodError(name, _, _)))
                if matches!(
                    name.as_str(),
                    "org.freedesktop.DBus.Error.ServiceUnknown" | "org.freedesktop.DBus.Error.NameHasNoOwner"
                ) =>
            {
                eprintln!("{}: {}", spec.id, tr("no running instance", "aucune instance lancée"));
                std::process::exit(1);
            }
            // l'app s'est arrêtée avant d'avoir répondu : pour « quit », c'est le résultat voulu
            Ok(Err(zbus::Error::MethodError(name, _, _)))
                if matches!(r, Remote::Unit("Quit")) && name.as_str() == "org.freedesktop.DBus.Error.NoReply" => {}
            Ok(Err(zbus::Error::MethodError(_, Some(detail), _))) => {
                eprintln!("{}: {detail}", spec.id);
                std::process::exit(1);
            }
            Ok(Err(e)) => {
                eprintln!("{}: {e}", spec.id);
                std::process::exit(1);
            }
            Err(_) => {
                eprintln!(
                    "{}: {}",
                    spec.id,
                    tr("the running instance did not answer", "l'instance lancée ne répond pas")
                );
                std::process::exit(1);
            }
        }
        return;
    }

    // ---------------------------------------------- première instance
    let mut start = launch_url.clone();
    match remote {
        None | Some(Remote::Unit("Show" | "Toggle")) => {}
        Some(Remote::Unit("Hide")) => hidden = true,
        Some(Remote::Open(t)) => start = Some(t),
        Some(Remote::Search(q)) => start = spec.search_url.map(|tpl| tpl.replace("{q}", &encode_query(&q))),
        // les commandes de pilotage pur ne demandent pas le nom (starts_app)
        Some(_) => unreachable!("pilotage pur traité plus haut"),
    }
    run_app(spec, rt, conn, shared, hidden, start);
}

fn run_app(
    spec: AppSpec,
    rt: tokio::runtime::Runtime,
    conn: Connection,
    shared: Arc<Shared>,
    hidden: bool,
    start: Option<String>,
) {
    // Pilote NVIDIA + Hyprland : la synchronisation explicite fait tomber le rendu
    // DMA-BUF de WebKitGTK (« Error 71 »). On la coupe, le rendu reste accéléré.
    if std::env::var_os("__NV_DISABLE_EXPLICIT_SYNC").is_none() {
        // SAFETY: aucun autre thread ne lit l'environnement à ce stade.
        unsafe { std::env::set_var("__NV_DISABLE_EXPLICIT_SYNC", "1") };
    }
    let (debug, fill) = (shared.debug, shared.fill);
    let settings = Settings::load(&spec);
    // Identité de la fenêtre (app_id Wayland, WM_CLASS X11) : « <id>-rs », quel
    // que soit le binaire qui lance l'app. C'est le StartupWMClass des lanceurs.
    gtk::glib::set_prgname(Some(format!("{}-rs", spec.id)));
    let event_loop = EventLoopBuilder::<Ev>::with_user_event().build();
    shared.attach(event_loop.create_proxy());

    let window = WindowBuilder::new()
        .with_title(spec.name)
        .with_decorations(false)
        .with_inner_size(LogicalSize::new(settings.width, settings.height))
        .with_min_inner_size(LogicalSize::new(400.0, 400.0))
        .with_maximized(settings.maximized)
        .with_visible(!hidden)
        .build(&event_loop)
        .expect("fenêtre");

    let base_dir = config::data_root();
    let data_dir = if dev_mode() {
        // copie du profil normal (session comprise) au premier lancement en dev
        let dev = base_dir.join(format!("{}-dev", spec.id));
        let main = base_dir.join(spec.id);
        if !dev.exists() && main.exists() {
            let _ = std::process::Command::new("cp").arg("-a").arg(&main).arg(&dev).status();
        }
        dev
    } else {
        base_dir.join(spec.id)
    };
    let _ = std::fs::create_dir_all(&data_dir);
    let imported_marker = data_dir.join(".chromium-imported");
    let mut context = WebContext::new(Some(data_dir.clone()));

    // Icône (notifications, tray) : celle du cache ; si le site n'a pas encore
    // donné la sienne, on va la chercher sans retarder l'ouverture.
    let icon_path = icon::ensure(spec.id, spec.icon_png);
    if spec.icon_png.is_none() && icon::is_placeholder(spec.id) {
        icon::fetch_in_background(spec.id, spec.home);
    }

    let hosts: &'static [&'static str] = spec.hosts;
    let ipc_shared = shared.clone();
    let title_shared = shared.clone();
    let nw_shared = shared.clone();
    let self_id = spec.id;
    let mut builder = WebViewBuilder::new_with_web_context(&mut context)
        .with_url("about:blank")
        .with_autoplay(true)
        .with_devtools(debug)
        .with_background_color((18, 18, 23, 255))
        .with_initialization_script_for_main_only(shell_js(fill), true)
        .with_ipc_handler(move |req: wry::http::Request<String>| {
            if !in_app(&req.uri().to_string(), hosts) {
                return;
            }
            let body = req.body();
            if body.len() > 4 * 1024 * 1024 {
                return;
            }
            let Ok(msg) = serde_json::from_str::<Value>(body) else { return };
            match msg.get("t").and_then(Value::as_str) {
                Some("op-fill") if ipc_shared.fill => ipc_shared.send(Ev::OpFill),
                Some("zoom") => {
                    let d = msg.get("d").and_then(Value::as_i64).unwrap_or(0).clamp(-1, 1) as i32;
                    ipc_shared.send(Ev::Zoom(d));
                }
                Some("reply") => {
                    let Some(id) = msg.get("id").and_then(Value::as_u64) else { return };
                    let ok = msg.get("ok").and_then(Value::as_bool).unwrap_or(false);
                    let v = msg.get("v").cloned().unwrap_or(Value::Null);
                    let r =
                        if ok { Ok(v) } else { Err(v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string())) };
                    ipc_shared.resolve(id, r);
                }
                _ => {}
            }
        })
        .with_document_title_changed_handler(move |t| title_shared.send(Ev::Title(t)))
        .with_new_window_req_handler(move |url, _| {
            if in_app(&url, hosts) {
                nw_shared.send(Ev::Open(url));
            } else {
                open_external(&url, self_id);
            }
            NewWindowResponse::Deny
        })
        .with_download_started_handler(|url, dest| {
            if dest.as_os_str().is_empty() || dest.is_dir() {
                let name = url
                    .split(['?', '#'])
                    .next()
                    .and_then(|u| u.rsplit('/').next())
                    .filter(|n| !n.is_empty() && !n.contains(".."))
                    .unwrap_or("download")
                    .to_string();
                *dest = dirs::download_dir().unwrap_or_else(|| PathBuf::from(".")).join(name);
            }
            true
        });
    if let Some(js) = spec.js {
        builder = builder.with_initialization_script_for_main_only(js, true);
    }
    let user_js = user_js_path(spec.id);
    if let Ok(js) = std::fs::read_to_string(&user_js) {
        eprintln!("{}: {} {}", spec.id, tr("user script", "script utilisateur"), user_js.display());
        builder = builder.with_initialization_script_for_main_only(js, true);
    }
    if let Some(ua) = spec.user_agent {
        builder = builder.with_user_agent(ua);
    }
    let webview = builder.build_gtk(window.default_vbox().expect("vbox GTK")).expect("WebView");
    let wk = webview.webview();
    if spec.media {
        media::enable(&wk, spec.id);
    }

    // CSS du site : le thème intégré de l'app, puis la feuille de l'utilisateur
    // par-dessus (~/.config/webapps-rs/<id>.css), relue dès qu'elle change, même
    // si elle est créée après le lancement. En mode développement (WEBAPP_DEV=1)
    // le fichier remplace le thème intégré : on y travaille sur une copie
    // complète du thème.
    let user_css = user_css_path(spec.id);
    let builtin_css = spec.css;
    let replace = dev_mode();
    let apply_css = {
        let wk = wk.clone();
        move |user: Option<&str>| {
            if let Some(ucm) = wk.user_content_manager() {
                ucm.remove_all_style_sheets();
                if let Some(css) = builtin_css.filter(|_| !(replace && user.is_some())) {
                    ucm.add_style_sheet(&style_sheet(css, hosts));
                }
                if let Some(css) = user {
                    ucm.add_style_sheet(&style_sheet(css, hosts));
                }
            }
        }
    };
    let first_css = std::fs::read_to_string(&user_css).ok();
    if first_css.is_some() {
        eprintln!("{}: {} {}", spec.id, tr("user style sheet", "feuille de style utilisateur"), user_css.display());
    }
    apply_css(first_css.as_deref());
    {
        let s = shared.clone();
        let path = user_css.clone();
        std::thread::spawn(move || {
            let mtime = |p: &PathBuf| std::fs::metadata(p).and_then(|m| m.modified()).ok();
            let mut last = mtime(&path);
            loop {
                std::thread::sleep(Duration::from_millis(600));
                let now = mtime(&path);
                if now != last {
                    last = now;
                    s.send(Ev::Css(std::fs::read_to_string(&path).ok()));
                }
            }
        });
    }

    // Clic de l'utilisateur vers un autre site → navigateur ; le reste
    // (iframes, redirections, connexions) reste dans l'app.
    wk.connect_decide_policy(move |_, decision, kind| {
        if kind != PolicyDecisionType::NavigationAction {
            return false;
        }
        let Some(nav) = decision.downcast_ref::<NavigationPolicyDecision>() else { return false };
        let Some(action) = nav.navigation_action() else { return false };
        if !action.is_user_gesture() {
            return false;
        }
        let Some(uri) = action.request().and_then(|r| r.uri()).map(|u| u.to_string()) else { return false };
        let external_scheme = uri.starts_with("mailto:") || uri.starts_with("tel:");
        let external_site = (uri.starts_with("https://") || uri.starts_with("http://")) && !in_app(&uri, hosts);
        if external_scheme || external_site {
            open_external(&uri, self_id);
            decision.ignore();
            return true;
        }
        false
    });

    // Notifications : autorisées pour le site, relayées en natif.
    let (notif_tx, notif_rx) = mpsc::unbounded_channel::<(String, String)>();
    let media_allowed = spec.media;
    wk.connect_permission_request(move |_, req| {
        if req.downcast_ref::<NotificationPermissionRequest>().is_some() {
            req.allow();
            return true;
        }
        // Apps « media » : micro, caméra, écran (portail) et noms des périphériques.
        if media_allowed
            && (req.downcast_ref::<webkit2gtk::UserMediaPermissionRequest>().is_some()
                || req.downcast_ref::<webkit2gtk::DeviceInfoPermissionRequest>().is_some())
        {
            req.allow();
            return true;
        }
        false
    });
    // Ctrl+Maj+L capté côté GTK, avant la page : un script du site ne peut
    // pas déclencher lui-même une demande d'identifiants. Sans programme
    // d'aide installé, le raccourci est laissé à la page.
    if fill {
        use gtk::prelude::WidgetExt;
        let s = shared.clone();
        wk.connect_key_press_event(move |_, ev| {
            let st = ev.state();
            let ctrl = st.contains(gtk::gdk::ModifierType::CONTROL_MASK);
            let shift = st.contains(gtk::gdk::ModifierType::SHIFT_MASK);
            let k = ev.keyval();
            if ctrl && shift && (k == gtk::gdk::keys::constants::L || k == gtk::gdk::keys::constants::l) {
                s.send(Ev::OpFill);
                return gtk::glib::Propagation::Stop;
            }
            gtk::glib::Propagation::Proceed
        });
    }
    let op_notif = notif_tx.clone();
    wk.connect_show_notification(move |_, n| {
        let title: String = n.title().map(|s| s.to_string()).unwrap_or_default().chars().take(200).collect();
        let body: String = n.body().map(|s| s.to_string()).unwrap_or_default().chars().take(500).collect();
        let _ = notif_tx.send((title, body));
        true
    });

    // Reprise de la session d'un navigateur Chromium au premier lancement
    // (WEBAPPS_NO_SESSION_IMPORT=1 pour ne jamais le faire tout seul).
    let cookie_domains = spec.cookie_domains;
    let app_id = spec.id;
    let import =
        move |wk: &webkit2gtk::WebView, browser: Option<&str>| match chromium::import(wk, cookie_domains, browser) {
            Some((b, n)) => {
                eprintln!("{app_id}: {} {} ({n} cookies)", tr("session imported from", "session reprise de"), b.name);
                true
            }
            None => {
                eprintln!(
                    "{app_id}: {}",
                    tr("no browser session to import", "aucune session de navigateur à reprendre")
                );
                false
            }
        };
    let auto_import = std::env::var_os("WEBAPPS_NO_SESSION_IMPORT").is_none();
    if auto_import && !imported_marker.exists() && !cookie_domains.is_empty() && import(&wk, None) {
        let _ = std::fs::write(&imported_marker, b"");
    }

    if (settings.zoom - 1.0).abs() > f64::EPSILON {
        let _ = webview.zoom(settings.zoom);
    }
    let first = start.as_deref().and_then(|t| resolve_target(&spec, t)).unwrap_or_else(|| spec.home.to_string());
    let _ = webview.load_url(&first);

    // ---------------------------------------------- tâches tokio
    rt.spawn(notifier(conn.clone(), shared.clone(), spec.id, notif_rx));
    if spec.tray {
        let s = shared.clone();
        let (png, id) = (std::fs::read(&icon_path).unwrap_or_default(), spec.id);
        rt.spawn(async move {
            if let Err(e) = tray::spawn(s, id, png).await {
                eprintln!("tray : {e}");
            }
        });
    }

    // ---------------------------------------------- boucle GTK
    let id = spec.id;
    let close_to_tray = spec.tray;
    let mut zoom = settings.zoom;
    let _rt = rt;
    let _context = context;
    let save_geometry = move |w: &tao::window::Window| {
        let maximized = w.is_maximized();
        let size = w.inner_size().to_logical::<f64>(w.scale_factor());
        Settings::update(id, |s| {
            s.maximized = maximized;
            if !maximized && size.width >= 400.0 && size.height >= 400.0 {
                s.width = size.width;
                s.height = size.height;
            }
        });
    };
    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;
        match event {
            Event::WindowEvent { event: WindowEvent::CloseRequested, .. } => {
                save_geometry(&window);
                if close_to_tray {
                    window.set_visible(false);
                } else {
                    *control_flow = ControlFlow::Exit;
                }
            }
            Event::UserEvent(ev) => match ev {
                Ev::Show => {
                    window.set_visible(true);
                    window.set_focus();
                }
                Ev::Hide => {
                    save_geometry(&window);
                    window.set_visible(false);
                }
                Ev::Toggle => {
                    if window.is_visible() && window.is_focused() {
                        save_geometry(&window);
                        window.set_visible(false);
                    } else {
                        if window.is_visible() {
                            window.set_visible(false);
                        }
                        window.set_visible(true);
                        window.set_focus();
                    }
                }
                Ev::Quit => {
                    save_geometry(&window);
                    *control_flow = ControlFlow::Exit;
                }
                Ev::Reload => {
                    let _ = webview.reload();
                }
                Ev::Open(target) => {
                    if let Some(url) = resolve_target(&spec, &target) {
                        let _ = webview.load_url(&url);
                    }
                }
                Ev::Zoom(d) => {
                    zoom = if d == 0 { 1.0 } else { ((zoom + 0.1 * d as f64) * 10.0).round() / 10.0 };
                    zoom = zoom.clamp(0.5, 2.5);
                    let _ = webview.zoom(zoom);
                    let z = zoom;
                    Settings::update(id, |s| s.zoom = z);
                }
                Ev::Title(t) => {
                    let t = t.trim();
                    window.set_title(if t.is_empty() { spec.name } else { t });
                }
                Ev::ImportSession(browser) => {
                    if import(&webview.webview(), browser.as_deref()) {
                        let _ = std::fs::write(&imported_marker, b"");
                        let _ = webview.reload();
                    }
                }
                Ev::Css(css) => apply_css(css.as_deref()),
                Ev::OpFill => {
                    let Ok(url) = webview.url() else { return };
                    if !url.starts_with("https://") || !in_app(&url, hosts) {
                        return;
                    }
                    let s = shared.clone();
                    // programme d'aide du gestionnaire de mots de passe ; voir opfill.rs
                    std::thread::spawn(move || {
                        let result = opfill::fill(&url);
                        s.send(Ev::OpFilled { url, result });
                    });
                }
                Ev::OpFilled { url, result } => {
                    // la page a pu changer pendant la demande : on ne remplit que
                    // si l'hôte est toujours le même
                    let same = webview.url().ok().and_then(|u| host_of(&u)) == host_of(&url);
                    match result {
                        Ok(json) if same => {
                            let Ok(v) = serde_json::from_str::<Value>(&json) else { return };
                            let data = serde_json::json!({
                                "username": v.get("username").and_then(Value::as_str).unwrap_or(""),
                                "password": v.get("password").and_then(Value::as_str).unwrap_or(""),
                            });
                            let js = FILL_JS.replace("__DATA__", &data.to_string());
                            let _ = webview.evaluate_script(&js);
                        }
                        Ok(_) => {}
                        Err(e) => {
                            let _ = op_notif.send((tr("Password manager", "Gestionnaire de mots de passe").into(), e));
                        }
                    }
                }
                Ev::JsCall { id: call, body } => {
                    let js = format!(
                        "(() => {{ const __id = {call}; \
                         if (!window.__ws) {{ try {{ window.ipc.postMessage(JSON.stringify({{t:'reply', id: __id, ok: false, v: 'page not ready'}})); }} catch (_) {{}} return; }} \
                         (async () => {{\n{body}\n}})().then(v => window.__ws.reply(__id, true, v), e => window.__ws.reply(__id, false, String((e && e.message) || e))); }})();"
                    );
                    let _ = webview.evaluate_script(&js);
                }
            },
            _ => {}
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(home: &'static str) -> AppSpec {
        AppSpec {
            id: "test",
            name: "Test",
            bus_name: "fr.piwi.webapps.Test",
            home,
            hosts: &["example.com", "example.net"],
            cookie_domains: &["example.com"],
            search_url: Some("https://example.com/search?q={q}"),
            icon_png: None,
            css: None,
            js: None,
            tray: false,
            media: false,
            webkit_dir: None,
            user_agent: None,
            size: (800.0, 600.0),
        }
    }

    #[test]
    fn liens_gardes_dans_l_app() {
        let hosts = ["example.com", "example.net"];
        assert!(in_app("https://example.com/a", &hosts));
        assert!(in_app("https://Sub.Example.com/a?b=c#d", &hosts));
        assert!(in_app("http://cdn.example.net:8080/", &hosts));
        assert!(!in_app("https://example.org/", &hosts));
        assert!(!in_app("https://notexample.com/", &hosts));
        assert!(!in_app("https://example.com.evil.test/", &hosts));
        assert!(!in_app("mailto:someone@example.com", &hosts));
        assert!(!in_app("", &hosts));
    }

    #[test]
    fn cibles_de_la_commande_open() {
        let s = spec("https://www.example.com/app/home?tab=1");
        assert_eq!(resolve_target(&s, "/settings").as_deref(), Some("https://www.example.com/settings"));
        assert_eq!(resolve_target(&s, "  /a?b=c  ").as_deref(), Some("https://www.example.com/a?b=c"));
        assert_eq!(resolve_target(&s, "https://other.test/x").as_deref(), Some("https://other.test/x"));
        assert_eq!(resolve_target(&s, "http://other.test/").as_deref(), Some("http://other.test/"));
        assert_eq!(resolve_target(&s, "javascript:alert(1)"), None);
        assert_eq!(resolve_target(&s, "file:///etc/passwd"), None);
        assert_eq!(resolve_target(&s, "settings"), None);
        // page d'accueil sans chemin
        let bare = spec("https://example.com");
        assert_eq!(resolve_target(&bare, "/x").as_deref(), Some("https://example.com/x"));
    }

    #[test]
    fn encodage_de_la_recherche() {
        assert_eq!(encode_query("rust webkit"), "rust+webkit");
        assert_eq!(encode_query("  a&b=c  "), "a%26b%3Dc");
        assert_eq!(encode_query("été/1"), "%C3%A9t%C3%A9%2F1");
        assert_eq!(encode_query("A-z_0.9~"), "A-z_0.9~");
    }

    #[test]
    fn pastille_de_remplissage_selon_le_programme_d_aide() {
        let on = shell_js(true);
        let off = shell_js(false);
        assert!(on.contains(r#"const FILL = "1" === "1";"#));
        assert!(off.contains(r#"const FILL = "0" === "1";"#));
        assert!(!on.contains("__WS_FILL"), "tous les jetons sont remplacés");
        assert!(on.contains("Ctrl+"));
    }

    #[test]
    fn aide_dans_la_commande_tapee() {
        let s = spec("https://example.com/");
        let text = usage(&s, "webapp-rs run test");
        assert!(text.contains("webapp-rs run test open"));
        assert!(text.contains("import-session [chromium|chrome|brave]"));
        assert!(text.contains(VERSION));
    }
}
