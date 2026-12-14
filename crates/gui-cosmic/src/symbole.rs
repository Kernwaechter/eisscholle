// SPDX-License-Identifier: GPL-3.0-or-later
//! Symbole als eingebettete SVG-Daten.
//!
//! **Warum eingebettet?** Das Programm soll als einzelne Datei laufen, ohne dass
//! beim Start irgendwo Bilddateien liegen müssen. Die Striche sind schwarz
//! gezeichnet und gelten für COSMIC als *symbolische* Symbole: COSMIC färbt sie
//! beim Zeichnen in der Textfarbe des Themas ein (hell oder dunkel), in der
//! Seitenleiste auch in der Akzentfarbe. Für Status-Symbole (Haken, Warnung)
//! gibt [`symbol_farbig`] eine Farbe aus dem Thema vor.
//!
//! Die Formen sind dieselben wie im UI-Design (24×24-Raster, Linienstärke 1,9).

use cosmic::widget::icon;
use cosmic::{Theme, theme};

/// Öffnet den SVG-Rahmen mit den gemeinsamen Strichwerten.
macro_rules! strichsymbol {
    ($inhalt:expr) => {
        concat!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" "##,
            r##"stroke="#000000" stroke-width="1.9" stroke-linecap="round" stroke-linejoin="round">"##,
            $inhalt,
            "</svg>"
        )
    };
}

/// Vier Kacheln: Übersicht.
pub const UEBERSICHT: &str = strichsymbol!(
    r#"<rect x="4" y="4" width="7" height="7" rx="1.5"/><rect x="13" y="4" width="7" height="7" rx="1.5"/><rect x="4" y="13" width="7" height="7" rx="1.5"/><rect x="13" y="13" width="7" height="7" rx="1.5"/>"#
);
/// Uhr: Zeitleiste.
pub const ZEITLEISTE: &str =
    strichsymbol!(r#"<circle cx="12" cy="12" r="8"/><path d="M12 7.5V12l3 2"/>"#);
/// Pfeil gegen den Uhrzeigersinn: Wiederherstellen.
pub const WIEDERHERSTELLEN: &str =
    strichsymbol!(r#"<path d="M4 12a8 8 0 1 0 2.6-5.9"/><path d="M4 5v4.5h4.5"/>"#);
/// Notizblatt: Problemreport.
pub const PROBLEMREPORT: &str = strichsymbol!(
    r#"<rect x="6" y="4" width="12" height="16" rx="2"/><path d="M9 9h6M9 13h6M9 17h3"/>"#
);
/// Schieberegler: Einstellungen.
pub const EINSTELLUNGEN: &str = strichsymbol!(
    r#"<path d="M5 8h9M18 8h1M5 16h1M10 16h9"/><circle cx="16" cy="8" r="2"/><circle cx="8" cy="16" r="2"/>"#
);
/// Haken: in Ordnung.
pub const HAKEN: &str = strichsymbol!(r#"<path d="M5 12.5l4.5 4.5L19 7.5"/>"#);
/// Dreieck mit Ausrufezeichen: braucht Aufmerksamkeit.
pub const WARNUNG: &str = strichsymbol!(
    r#"<path d="M12 7v6M12 17v.01"/><path d="M10.3 4.4L3 18a2 2 0 0 0 1.7 3h14.6a2 2 0 0 0 1.7-3L13.7 4.4a2 2 0 0 0-3.4 0z"/>"#
);

/// Das Logo: eine Eisscholle. Hat eigene Farben und wird nicht eingefärbt.
pub const LOGO: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 34 34"><path d="M4 22l6-12 9-4 11 7-2 11-12 4z" fill="#1B6A9A"/><path d="M10 10l9-4 4 12-13 4z" fill="#FFFFFF" opacity=".35"/></svg>"##;

/// Ein symbolisches Symbol (COSMIC färbt es passend zum Thema ein).
pub fn handle(daten: &'static str) -> icon::Handle {
    let mut h = icon::from_svg_bytes(daten.as_bytes());
    h.symbolic = true;
    h
}

/// Ein Symbol in der Textfarbe des Themas.
pub fn symbol(daten: &'static str, groesse: u16) -> icon::Icon {
    icon::icon(handle(daten)).size(groesse)
}

/// Farbe eines Status-Symbols, immer aus dem aktuellen COSMIC-Thema.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Statusfarbe {
    /// Grün: in Ordnung.
    Erfolg,
    /// Gelb/Orange: braucht Aufmerksamkeit.
    Warnung,
}

/// Ein Status-Symbol in Erfolgs- oder Warnfarbe des Themas.
pub fn symbol_farbig(daten: &'static str, groesse: u16, farbe: Statusfarbe) -> icon::Icon {
    symbol(daten, groesse).class(theme::Svg::custom(move |t: &Theme| {
        let c = t.cosmic();
        cosmic::iced::widget::svg::Style {
            color: Some(match farbe {
                Statusfarbe::Erfolg => c.success_color().into(),
                Statusfarbe::Warnung => c.warning_color().into(),
            }),
        }
    }))
}

/// Das Logo in der gewünschten Größe, ohne Einfärbung.
pub fn logo(groesse: u16) -> icon::Icon {
    icon::icon(icon::from_svg_bytes(LOGO.as_bytes())).size(groesse)
}
