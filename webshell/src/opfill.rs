//! Remplissage des identifiants par un gestionnaire de mots de passe (pastille
//! clé dans les champs mot de passe, Ctrl+Maj+L). Facultatif : rien n'est
//! affiché tant qu'aucun programme d'aide n'est installé.
//!
//! Le programme d'aide est `op-glass` (1Password) s'il est dans le `PATH`, ou
//! celui que désigne `WEBAPPS_FILL_HELPER` (`none` pour couper). Contrat : `<aide> fill-url URL`
//! écrit sur sa sortie un JSON `{"username": "…", "password": "…"}` pour le
//! site demandé, ou sort en erreur avec un message sur stderr. N'importe quel
//! gestionnaire (Bitwarden, pass, KeePassXC…) peut donc être branché par un
//! petit script.
//!
//! Cas d'Omarchy avec 1Password : 1Password refuse les appels `op` venus du processus de l'app (« connection
//! reset », « non autorisé ») mais accepte ceux des processus lancés par le
//! shell Omarchy (Quickshell). La demande passe donc par l'IPC du widget
//! piwi.onepassword-glass (`omarchy-shell piwi.onepassword-glass fill URL
//! FIFO`, qui rend la main aussitôt) ; le widget lance `op-glass fill-url URL
//! --to FIFO`, qui écrit la réponse JSON ({username,password,title} ou
//! {error}) dans une FIFO privée : 0600, nom aléatoire, dans
//! $XDG_RUNTIME_DIR/webapps-rs/ (dossier 0700). Les secrets ne passent jamais
//! en argument de commande ni dans un fichier ordinaire.
//!
//! Repli : appel direct d'op-glass, seulement si le shell n'a pas pris la
//! demande (shell arrêté, widget absent ou ancien).

use std::ffi::CString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Read};
use std::os::fd::AsRawFd;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;

use crate::i18n::tr;
use crate::registry::find_bin;

/// Attente maximale de la réponse du widget (validation 1Password comprise).
const TIMEOUT: Duration = Duration::from_secs(40);
/// Taille maximale acceptée pour la réponse.
const MAX_REPLY: usize = 64 * 1024;

/// Programme d'aide installé, s'il y en a un. `WEBAPPS_FILL_HELPER=none`
/// (ou vide) coupe la fonction, même si op-glass est installé.
fn helper() -> Option<PathBuf> {
    match std::env::var("WEBAPPS_FILL_HELPER") {
        Ok(name) if matches!(name.trim(), "" | "none") => None,
        Ok(name) => find_bin(name.trim()),
        Err(_) => find_bin("op-glass"),
    }
}

/// Vrai si le remplissage est possible : c'est ce qui active la pastille et
/// le raccourci.
pub(crate) fn available() -> bool {
    helper().is_some()
}

/// JSON {username,password,title} du meilleur identifiant pour `url`, ou
/// message d'erreur lisible.
pub(crate) fn fill(url: &str) -> Result<String, String> {
    // Le détour par le shell Omarchy ne concerne que op-glass.
    let omarchy = std::env::var_os("WEBAPPS_FILL_HELPER").is_none() && find_bin("omarchy-shell").is_some();
    match omarchy.then(|| via_shell(url)).flatten() {
        Some(result) => result,
        None => direct(url),
    }
}

/// `None` si le shell n'a pas pris la demande (on passe alors au repli).
fn via_shell(url: &str) -> Option<Result<String, String>> {
    let fifo = match Fifo::create() {
        Ok(f) => f,
        Err(e) => {
            eprintln!("webshell: FIFO 1Password impossible ({e}), appel direct d'op-glass");
            return None;
        }
    };
    // Lecteur ouvert avant l'appel : op-glass trouve la FIFO prête et ne
    // reste pas bloqué à l'ouverture.
    let reader = match OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(&fifo.path) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("webshell: FIFO 1Password illisible ({e}), appel direct d'op-glass");
            return None;
        }
    };
    let mut cmd = Command::new("omarchy-shell");
    cmd.args(["piwi.onepassword-glass", "fill", url])
        .arg(&fifo.path)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if std::env::var_os("OMARCHY_PATH").is_none() {
        cmd.env("OMARCHY_PATH", "/usr/share/omarchy");
    }
    match cmd.output() {
        Ok(o) if o.status.success() && String::from_utf8_lossy(&o.stdout).trim() == "ok" => {}
        Ok(o) => {
            let why =
                format!("{} {}", String::from_utf8_lossy(&o.stdout).trim(), String::from_utf8_lossy(&o.stderr).trim());
            eprintln!("webshell: le shell n'a pas pris la demande 1Password ({}), appel direct d'op-glass", why.trim());
            return None;
        }
        Err(e) => {
            eprintln!("webshell: omarchy-shell introuvable ({e}), appel direct d'op-glass");
            return None;
        }
    }
    let result = read_reply(&reader).and_then(|text| {
        let v: Value =
            serde_json::from_str(text.trim()).map_err(|_| "réponse illisible du widget 1Password".to_string())?;
        match v.get("error").and_then(Value::as_str) {
            Some(e) => Err(e.to_string()),
            None => Ok(text),
        }
    });
    drop(reader);
    drop(fifo);
    Some(result)
}

/// Lit la FIFO jusqu'à la fermeture côté op-glass, dans la limite de TIMEOUT.
/// Tant qu'aucun écrivain ne s'est présenté, poll() attend (ni POLLIN ni
/// POLLHUP) ; une fois l'écrivain parti, read() renvoie 0.
fn read_reply(file: &File) -> Result<String, String> {
    let deadline = Instant::now() + TIMEOUT;
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(tr(
                "The password manager did not answer in time (approve its access request, then try again)",
                "1Password n'a pas répondu à temps (valide la demande d'accès dans 1Password, puis réessaie)",
            )
            .into());
        }
        let mut pfd = libc::pollfd { fd: file.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        let ms = left.as_millis().clamp(1, i32::MAX as u128) as libc::c_int;
        // SAFETY: un seul pollfd valide, durée de vie couvrant l'appel.
        let n = unsafe { libc::poll(&mut pfd, 1, ms) };
        if n < 0 {
            let e = io::Error::last_os_error();
            if e.kind() == ErrorKind::Interrupted {
                continue;
            }
            return Err(format!("attente de la réponse 1Password impossible : {e}"));
        }
        if n == 0 {
            continue;
        }
        match (&*file).read(&mut chunk) {
            Ok(0) => break,
            Ok(k) => {
                buf.extend_from_slice(&chunk[..k]);
                if buf.len() > MAX_REPLY {
                    return Err("réponse 1Password trop volumineuse".into());
                }
            }
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::Interrupted) => {}
            Err(e) => return Err(format!("lecture de la réponse 1Password impossible : {e}")),
        }
    }
    if buf.is_empty() {
        return Err("1Password n'a rien renvoyé (demande interrompue)".into());
    }
    String::from_utf8(buf).map_err(|_| "réponse 1Password illisible".into())
}

/// Chemin direct : le programme d'aide est lancé par l'app elle-même.
fn direct(url: &str) -> Result<String, String> {
    let helper = helper()
        .ok_or_else(|| tr("no password-manager helper installed", "aucun programme d'aide installé").to_string())?;
    run_helper(&helper, url)
}

fn run_helper(helper: &std::path::Path, url: &str) -> Result<String, String> {
    let out = Command::new(helper).arg("fill-url").arg(url).stdin(Stdio::null()).output();
    match out {
        Ok(o) if o.status.success() => {
            let text = String::from_utf8_lossy(&o.stdout).into_owned();
            match serde_json::from_str::<Value>(text.trim()) {
                Ok(v) if v.is_object() => Ok(text),
                _ => Err(tr("unreadable answer from the helper", "réponse illisible du programme d'aide").into()),
            }
        }
        Ok(o) => {
            let name = helper.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            Err(String::from_utf8_lossy(&o.stderr).trim().replace(&format!("{name}: "), ""))
        }
        Err(e) => Err(format!("{} : {e}", helper.display())),
    }
}

/// FIFO privée, supprimée à la destruction.
struct Fifo {
    path: PathBuf,
}

impl Fifo {
    fn create() -> io::Result<Fifo> {
        // SAFETY: getuid() ne peut pas échouer.
        let uid = unsafe { libc::getuid() };
        // sans dossier d'exécution (conteneur, session minimale) : dossier privé
        // de /tmp, soumis aux mêmes contrôles de propriétaire et de droits
        let dir = dirs::runtime_dir()
            .or_else(|| Some(PathBuf::from(format!("/run/user/{uid}"))).filter(|p| p.is_dir()))
            .map(|base| base.join("webapps-rs"))
            .unwrap_or_else(|| std::env::temp_dir().join(format!("webapps-rs-{uid}")));
        match fs::DirBuilder::new().mode(0o700).create(&dir) {
            Ok(()) => {}
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
        let meta = fs::symlink_metadata(&dir)?;
        if !meta.is_dir() || meta.uid() != uid {
            return Err(io::Error::other(format!("{} n'est pas un dossier à toi", dir.display())));
        }
        if meta.mode() & 0o777 != 0o700 {
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
        }
        for _ in 0..4 {
            let path = dir.join(format!("fill-{}", random_hex(12)?));
            let c = CString::new(path.as_os_str().as_bytes()).map_err(io::Error::other)?;
            // SAFETY: chemin C valide et terminé par un NUL.
            if unsafe { libc::mkfifo(c.as_ptr(), 0o600) } == 0 {
                let fifo = Fifo { path };
                // umask ne peut que retirer des droits : on remet 0600 au cas où
                fs::set_permissions(&fifo.path, fs::Permissions::from_mode(0o600))?;
                return Ok(fifo);
            }
            let e = io::Error::last_os_error();
            if e.kind() != ErrorKind::AlreadyExists {
                return Err(e);
            }
        }
        Err(io::Error::other("aucun nom de FIFO libre"))
    }
}

impl Drop for Fifo {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn random_hex(n: usize) -> io::Result<String> {
    let mut b = vec![0u8; n];
    File::open("/dev/urandom")?.read_exact(&mut b)?;
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn fifo_privee_lue_jusqu_a_la_fermeture() {
        let fifo = Fifo::create().unwrap();
        let path = fifo.path.clone();
        let meta = fs::metadata(&path).unwrap();
        assert_eq!(meta.mode() & 0o777, 0o600);
        assert_eq!(fs::metadata(path.parent().unwrap()).unwrap().mode() & 0o777, 0o700);
        let reader = OpenOptions::new().read(true).custom_flags(libc::O_NONBLOCK).open(&path).unwrap();
        let p = path.clone();
        let w = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(300));
            let mut f = OpenOptions::new().write(true).open(&p).unwrap();
            f.write_all(br#"{"title":"t","username":"u","password":"p"}"#).unwrap();
        });
        let text = read_reply(&reader).unwrap();
        w.join().unwrap();
        assert!(text.contains(r#""title":"t""#));
        drop(reader);
        drop(fifo);
        assert!(!path.exists());
    }

    fn script(name: &str, body: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("webshell-test-helper-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        path
    }

    #[test]
    fn contrat_du_programme_d_aide() {
        // reçoit « fill-url URL », répond en JSON sur sa sortie
        let ok =
            script("ok", r#"[ "$1" = fill-url ] || exit 9; printf '{"username":"u","password":"p","url":"%s"}' "$2""#);
        let text = run_helper(&ok, "https://example.com/login").unwrap();
        let v: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["username"], "u");
        assert_eq!(v["url"], "https://example.com/login");

        // erreur : le message de stderr est rendu sans le préfixe « nom: »
        let refuse = script("refuse", r#"echo "refuse: accès refusé" >&2; exit 1"#);
        assert_eq!(run_helper(&refuse, "https://example.com/").unwrap_err(), "accès refusé");

        // sortie qui n'est pas du JSON
        let bavard = script("bavard", "echo bonjour");
        assert!(run_helper(&bavard, "https://example.com/").is_err());
        let _ = fs::remove_dir_all(ok.parent().unwrap());
    }
}
