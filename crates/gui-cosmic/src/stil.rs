// SPDX-License-Identifier: GPL-3.0-or-later
//! Gemeinsame Bausteine im COSMIC-Stil.
//!
//! **Warum kaum eigene Farben?** Eine COSMIC-App soll aussehen wie der Rest des
//! Desktops: Hell/Dunkel, Akzentfarbe, Eckenradien und Abstände kommen aus den
//! Systemeinstellungen (`cosmic-settings`) und ändern sich live mit. Darum
//! nimmt jede Farbe hier ihren Wert aus dem aktiven Thema ([`Theme::cosmic`]),
//! und Abstände aus [`theme::spacing`]. Fest steht nur das Logo.

use std::borrow::Cow;

use cosmic::iced::widget::{container, text as iced_text};
use cosmic::iced::{Background, Border, Color, Length};
use cosmic::widget::{self, text};
use cosmic::{Element, Theme, theme};

/// Größte Breite des Inhalts; breitere Fenster bekommen Rand links und rechts.
pub const INHALT_BREITE: f32 = 820.0;

/// Überschrift einer Seite mit einem Satz darunter.
pub fn seitenkopf<'a, M: 'a>(
    titel: impl Into<Cow<'a, str>> + 'a,
    unterzeile: impl Into<Cow<'a, str>> + 'a,
) -> Element<'a, M> {
    widget::column::with_capacity(2)
        .push(text::title3(titel))
        .push(gedaempft(unterzeile))
        .spacing(theme::spacing().space_xxs)
        .into()
}

/// Eine Karte mit Überschrift, wie die Abschnitte in den COSMIC-Einstellungen.
pub fn karte<'a, M: Clone + 'static>(
    titel: impl Into<Cow<'a, str>>,
    inhalt: impl Into<Element<'a, M>>,
) -> Element<'a, M> {
    widget::settings::section()
        .title(titel)
        .add(inhalt.into())
        .into()
}

/// Eine Spalte mit dem üblichen Abstand zwischen Bausteinen einer Karte.
pub fn spalte<'a, M: 'a>() -> widget::Column<'a, M, Theme> {
    widget::Column::new().spacing(theme::spacing().space_s)
}

/// Eine Zeile mit dem üblichen Abstand zwischen Knöpfen.
pub fn knopfzeile<'a, M: 'a>() -> widget::Row<'a, M, Theme> {
    widget::Row::new().spacing(theme::spacing().space_xs)
}

/// Nebentext (Erklärungen, Untertitel): etwas blasser als normaler Text.
pub fn gedaempft<'a>(satz: impl Into<Cow<'a, str>> + 'a) -> widget::Text<'a, Theme> {
    text::body(satz).class(theme::Text::Custom(stil_gedaempft))
}

/// Text in der Erfolgsfarbe des Themas.
pub fn erfolg<'a>(satz: impl Into<Cow<'a, str>> + 'a) -> widget::Text<'a, Theme> {
    text::body(satz).class(theme::Text::Custom(stil_erfolg))
}

/// Text in der Warnfarbe des Themas.
pub fn warnung<'a>(satz: impl Into<Cow<'a, str>> + 'a) -> widget::Text<'a, Theme> {
    text::body(satz).class(theme::Text::Custom(stil_warnung))
}

/// Befehle und Schlüssel: Festbreitenschrift in einem abgesetzten Kasten.
pub fn codekasten<'a, M: 'a>(inhalt: impl Into<Cow<'a, str>> + 'a) -> Element<'a, M> {
    widget::container(text::monotext(inhalt))
        .padding([theme::spacing().space_xs, theme::spacing().space_s])
        .width(Length::Fill)
        .class(theme::Container::custom(stil_codekasten))
        .into()
}

/// Großer Kasten für den Wiederherstellungsschlüssel.
pub fn schluesselkasten<'a, M: 'a>(schluessel: &'a str) -> Element<'a, M> {
    widget::container(widget::text(schluessel).size(22).font(cosmic::font::mono()))
        .padding([theme::spacing().space_s, theme::spacing().space_m])
        .width(Length::Fill)
        .class(theme::Container::custom(stil_codekasten))
        .into()
}

/// Hinweiskasten (etwas fehlt, etwas ist wichtig): getönt in der Warnfarbe.
pub fn hinweiskasten<'a, M: 'a>(inhalt: impl Into<Element<'a, M>>) -> Element<'a, M> {
    widget::container(inhalt)
        .padding(theme::spacing().space_s)
        .width(Length::Fill)
        .class(theme::Container::custom(stil_hinweiskasten))
        .into()
}

/// Textstil: Vordergrundfarbe mit etwas Transparenz.
fn stil_gedaempft(t: &Theme) -> iced_text::Style {
    let mut farbe: Color = t.cosmic().on_bg_color().into();
    farbe.a *= 0.72;
    textstil(t, farbe)
}

/// Textstil: Erfolgsfarbe.
fn stil_erfolg(t: &Theme) -> iced_text::Style {
    textstil(t, t.cosmic().success_text_color().into())
}

/// Textstil: Warnfarbe.
fn stil_warnung(t: &Theme) -> iced_text::Style {
    textstil(t, t.cosmic().warning_text_color().into())
}

/// Gemeinsamer Teil der Textstile (Markierung wie im übrigen COSMIC).
fn textstil(t: &Theme, farbe: Color) -> iced_text::Style {
    let c = t.cosmic();
    iced_text::Style {
        color: Some(farbe),
        selected_fill: c.accent.base.into(),
        selected_text_color: Some(c.on_accent_color().into()),
    }
}

/// Kastenstil für Code: Hintergrund der Bedienelemente, kleiner Eckenradius.
fn stil_codekasten(t: &Theme) -> container::Style {
    let c = t.cosmic();
    container::Style {
        background: Some(Background::Color(c.bg_component_color().into())),
        border: Border {
            color: c.bg_divider().into(),
            width: 1.0,
            radius: c.corner_radii.radius_s.into(),
        },
        ..container::Style::default()
    }
}

/// Kastenstil für Hinweise: Warnfarbe leicht getönt, Rand in Warnfarbe.
fn stil_hinweiskasten(t: &Theme) -> container::Style {
    let c = t.cosmic();
    let mut grund: Color = c.warning_color().into();
    grund.a = 0.12;
    container::Style {
        background: Some(Background::Color(grund)),
        border: Border {
            color: c.warning_color().into(),
            width: 1.0,
            radius: c.corner_radii.radius_m.into(),
        },
        ..container::Style::default()
    }
}
