//! Lanceurs de bureau (`.desktop`) des apps ajoutées avec `webapp-rs add`,
//! écrits dans `~/.local/share/applications/` (aucun droit root).

use std::path::{Path, PathBuf};

pub fn applications_dir() -> PathBuf {
    dirs::data_dir().unwrap_or_else(|| PathBuf::from(".")).join("applications")
}

pub fn launcher_path(id: &str) -> PathBuf {
    applications_dir().join(format!("webapp-rs-{id}.desktop"))
}

/// Valeur d'une clé texte : pas de retour à la ligne, antislash doublé.
fn escape_value(s: &str) -> String {
    s.replace('\\', "\\\\").replace(['\n', '\r'], " ")
}

/// Argument de la clé `Exec` (spécification Desktop Entry) : entre guillemets
/// dès qu'il contient un caractère réservé, « % » doublé.
fn quote_exec_arg(arg: &str) -> String {
    const RESERVED: &[char] =
        &[' ', '\t', '\n', '"', '\'', '\\', '>', '<', '~', '|', '&', ';', '$', '*', '?', '#', '(', ')', '`'];
    let arg = arg.replace('%', "%%");
    if !arg.is_empty() && !arg.contains(RESERVED) {
        return arg;
    }
    let mut out = String::from("\"");
    for c in arg.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('"');
    // l'antislash est aussi le caractère d'échappement des valeurs de chaîne
    out.replace('\\', "\\\\")
}

/// Contenu du fichier `.desktop` d'une app.
pub fn entry(id: &str, name: &str, exec: &[&str], icon: &Path) -> String {
    let exec: Vec<String> = exec.iter().map(|a| quote_exec_arg(a)).collect();
    format!(
        "[Desktop Entry]\n\
         Version=1.0\n\
         Type=Application\n\
         Name={name}\n\
         Comment={name} (webapps-rs)\n\
         Exec={exec} %U\n\
         Icon={icon}\n\
         Terminal=false\n\
         StartupNotify=false\n\
         StartupWMClass={id}-rs\n\
         Categories=Network;\n",
        name = escape_value(name),
        exec = exec.join(" "),
        icon = escape_value(&icon.to_string_lossy()),
    )
}

/// Écrit le lanceur de l'app `id`, lancée par `exe run <id>`.
pub fn write_launcher(id: &str, name: &str, exe: &Path, icon: &Path) -> anyhow::Result<PathBuf> {
    let file = launcher_path(id);
    std::fs::create_dir_all(applications_dir())?;
    std::fs::write(&file, entry(id, name, &[&exe.to_string_lossy(), "run", id], icon))?;
    refresh_database();
    Ok(file)
}

/// Supprime le lanceur ; vrai s'il existait.
pub fn remove_launcher(id: &str) -> bool {
    let removed = std::fs::remove_file(launcher_path(id)).is_ok();
    if removed {
        refresh_database();
    }
    removed
}

/// Facultatif : certains bureaux ne voient un nouveau lanceur qu'après ça.
fn refresh_database() {
    let _ = std::process::Command::new("update-desktop-database")
        .arg(applications_dir())
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_exec() {
        assert_eq!(quote_exec_arg("/usr/bin/webapp-rs"), "/usr/bin/webapp-rs");
        assert_eq!(quote_exec_arg("/home/a b/webapp-rs"), "\"/home/a b/webapp-rs\"");
        assert_eq!(quote_exec_arg("50%"), "50%%");
        assert_eq!(quote_exec_arg("a$b"), "\"a\\\\$b\"");
        assert_eq!(quote_exec_arg(""), "\"\"");
    }

    #[test]
    fn contenu_du_lanceur() {
        let text = entry("notes", "Mes\nnotes", &["/opt/my apps/webapp-rs", "run", "notes"], Path::new("/i/notes.png"));
        assert!(text.starts_with("[Desktop Entry]\n"));
        assert!(text.contains("\nName=Mes notes\n"));
        assert!(text.contains("\nExec=\"/opt/my apps/webapp-rs\" run notes %U\n"));
        assert!(text.contains("\nIcon=/i/notes.png\n"));
        assert!(text.contains("\nStartupWMClass=notes-rs\n"));
        assert_eq!(launcher_path("notes").file_name().unwrap(), "webapp-rs-notes.desktop");
    }
}
