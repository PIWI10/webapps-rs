//! Icône tray optionnelle (StatusNotifierItem) : afficher/masquer, recharger, quitter.

use std::sync::Arc;

use ksni::menu::StandardItem;
use ksni::{MenuItem, Tray, TrayMethods};

use crate::i18n::tr;
use crate::{Ev, Shared};

struct AppTray {
    s: Arc<Shared>,
    id: &'static str,
    icons: Vec<ksni::Icon>,
}

impl Tray for AppTray {
    fn id(&self) -> String {
        format!("webapp-{}", self.id)
    }
    fn title(&self) -> String {
        self.s.name.to_string()
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        self.icons.clone()
    }
    fn activate(&mut self, _x: i32, _y: i32) {
        self.s.send(Ev::Toggle);
    }
    fn menu(&self) -> Vec<MenuItem<Self>> {
        let item = |label: &str, f: fn(&Shared)| -> MenuItem<Self> {
            StandardItem { label: label.into(), activate: Box::new(move |t: &mut Self| f(&t.s)), ..Default::default() }
                .into()
        };
        vec![
            item(tr("Show / hide", "Afficher / masquer"), |s| s.send(Ev::Toggle)),
            item(tr("Reload", "Recharger"), |s| s.send(Ev::Reload)),
            MenuItem::Separator,
            item(tr("Quit", "Quitter"), |s| s.send(Ev::Quit)),
        ]
    }
}

/// PNG → ARGB32 big-endian (format StatusNotifierItem).
fn decode(bytes: &[u8]) -> Option<ksni::Icon> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let px = &buf[..info.buffer_size()];
    let mut data = Vec::with_capacity((info.width * info.height * 4) as usize);
    match info.color_type {
        png::ColorType::Rgba => {
            px.as_chunks::<4>().0.iter().for_each(|p| data.extend_from_slice(&[p[3], p[0], p[1], p[2]]))
        }
        png::ColorType::Rgb => {
            px.as_chunks::<3>().0.iter().for_each(|p| data.extend_from_slice(&[255, p[0], p[1], p[2]]))
        }
        png::ColorType::GrayscaleAlpha => {
            px.as_chunks::<2>().0.iter().for_each(|p| data.extend_from_slice(&[p[1], p[0], p[0], p[0]]))
        }
        png::ColorType::Grayscale => px.iter().for_each(|g| data.extend_from_slice(&[255, *g, *g, *g])),
        _ => return None,
    }
    Some(ksni::Icon { width: info.width as i32, height: info.height as i32, data })
}

pub(crate) async fn spawn(s: Arc<Shared>, id: &'static str, png: Vec<u8>) -> anyhow::Result<()> {
    // une icône de site illisible ne doit pas laisser le tray vide
    let icons = decode(&png).or_else(|| decode(crate::icon::NEUTRAL)).into_iter().collect();
    let _handle = AppTray { s, id, icons }.spawn().await?;
    // garder la tâche (et donc l'icône) en vie
    std::future::pending::<()>().await;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn icone_neutre_decodee_en_argb() {
        let icon = super::decode(crate::icon::NEUTRAL).expect("PNG lisible");
        assert_eq!((icon.width, icon.height), (256, 256));
        assert_eq!(icon.data.len(), 256 * 256 * 4);
        // coin transparent : alpha (premier octet en ARGB) à zéro
        assert_eq!(icon.data[0], 0);
    }
}
