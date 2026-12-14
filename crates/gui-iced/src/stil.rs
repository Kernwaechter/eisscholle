// SPDX-License-Identifier: GPL-3.0-or-later
//! Wiederverwendbare Stile und Widget-Helfer für Karten, Knöpfe und Plaketten.

use iced::widget::{button, checkbox, container, text, text_input};
use iced::{Alignment, Background, Border, Color, Element, Fill, Shadow, Theme, Vector};

use crate::farben;

/// Zentrierter Text innerhalb eines 44px-Knopfs.
pub fn knopf_text<'a, M: 'a>(beschriftung: impl text::IntoFragment<'a>) -> Element<'a, M> {
    container(text(beschriftung).size(15))
        .height(Fill)
        .align_y(Alignment::Center)
        .into()
}

/// Weiße Karte mit feinem Rand, dezentem Schatten und runden Ecken (Radius 14).
pub fn karte(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(farben::KARTE)),
        border: Border {
            color: farben::RAND,
            width: 1.0,
            radius: 14.0.into(),
        },
        shadow: Shadow {
            color: Color {
                a: 0.05,
                ..farben::TEXT
            },
            offset: Vector::new(0.0, 2.0),
            blur_radius: 10.0,
        },
        ..container::Style::default()
    }
}

/// Hintergrund der Seitenleiste mit rechter Trennlinie.
pub fn seitenleiste(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(farben::SEITENLEISTE)),
        border: Border {
            color: farben::RAND,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..container::Style::default()
    }
}

/// Feine waagerechte Trennlinie innerhalb einer Karte.
pub fn trennlinie(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(farben::RAND)),
        ..container::Style::default()
    }
}

/// Dezente Status-Plakette („in Ordnung" oder „fehlt").
pub fn status_plakette(in_ordnung: bool) -> impl Fn(&Theme) -> container::Style {
    move |_theme| container::Style {
        background: Some(Background::Color(if in_ordnung {
            farben::OK_HELL
        } else {
            farben::HINWEIS_HINTERGRUND
        })),
        border: Border::default().rounded(999.0),
        ..container::Style::default()
    }
}

/// Hintergrund hinter allem (Fensterfläche).
pub fn fenster(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(farben::GRUND)),
        ..container::Style::default()
    }
}

/// Gelber Kasten für Hinweise, die Aufmerksamkeit brauchen.
pub fn hinweiskasten(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(farben::HINWEIS_HINTERGRUND)),
        border: Border {
            color: Color {
                a: 0.25,
                ..farben::HINWEIS_SYMBOL
            },
            width: 1.0,
            radius: 10.0.into(),
        },
        ..container::Style::default()
    }
}

/// Weißer Kasten für einen Befehl zum Kopieren (innerhalb des Hinweiskastens).
pub fn codekasten(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(Background::Color(farben::KARTE)),
        border: Border {
            color: farben::RAND,
            width: 1.0,
            radius: 8.0.into(),
        },
        ..container::Style::default()
    }
}

/// Stil eines Eintrags der Seitenleiste.
pub fn nav_knopf(aktiv: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_theme, status| {
        let schwebt = matches!(status, button::Status::Hovered | button::Status::Pressed);
        let hintergrund = if aktiv {
            Some(Background::Color(farben::KARTE))
        } else if schwebt {
            Some(Background::Color(farben::GRUND))
        } else {
            None
        };
        let rahmen = if aktiv {
            Border {
                color: farben::RAND,
                width: 1.0,
                radius: 10.0.into(),
            }
        } else {
            Border::default().rounded(10.0)
        };
        let schatten = if aktiv {
            Shadow {
                color: Color {
                    a: 0.08,
                    ..farben::TEXT
                },
                offset: Vector::new(0.0, 1.0),
                blur_radius: 4.0,
            }
        } else {
            Shadow::default()
        };
        button::Style {
            background: hintergrund,
            text_color: if aktiv { farben::AKZENT } else { farben::TEXT },
            border: rahmen,
            shadow: schatten,
            ..button::Style::default()
        }
    }
}

/// Knopf mit Umriss in der Akzentfarbe (zweitrangige Aktion).
pub fn knopf_umriss(_theme: &Theme, status: button::Status) -> button::Style {
    let schwebt = matches!(status, button::Status::Hovered | button::Status::Pressed);
    button::Style {
        background: Some(Background::Color(if schwebt {
            farben::AKZENT_HELL
        } else {
            farben::KARTE
        })),
        text_color: farben::AKZENT,
        border: Border {
            color: farben::AKZENT,
            width: 1.2,
            radius: 10.0.into(),
        },
        ..button::Style::default()
    }
}

/// Gefüllter Knopf in der Akzentfarbe (Hauptaktion einer Karte).
pub fn knopf_gefuellt(_theme: &Theme, status: button::Status) -> button::Style {
    let (hintergrund, text) = match status {
        button::Status::Disabled => (
            Color {
                a: 0.35,
                ..farben::AKZENT
            },
            Color::WHITE,
        ),
        button::Status::Hovered | button::Status::Pressed => (farben::AKZENT_DUNKEL, Color::WHITE),
        button::Status::Active => (farben::AKZENT, Color::WHITE),
    };
    button::Style {
        background: Some(Background::Color(hintergrund)),
        text_color: text,
        border: Border::default().rounded(10.0),
        ..button::Style::default()
    }
}

/// Kontrollkästchen in der Akzentfarbe statt im Standard-Indigo.
pub fn kaestchen(_theme: &Theme, status: checkbox::Status) -> checkbox::Style {
    let (gesetzt, schwebt) = match status {
        checkbox::Status::Active { is_checked } => (is_checked, false),
        checkbox::Status::Hovered { is_checked } => (is_checked, true),
        checkbox::Status::Disabled { is_checked } => (is_checked, false),
    };
    let rand = if gesetzt || schwebt {
        farben::AKZENT
    } else {
        farben::GEDAEMPFT
    };
    checkbox::Style {
        background: Background::Color(if gesetzt {
            farben::AKZENT
        } else {
            farben::KARTE
        }),
        icon_color: Color::WHITE,
        border: Border {
            color: rand,
            width: 1.5,
            radius: 6.0.into(),
        },
        text_color: Some(farben::TEXT),
    }
}

/// Eingabefeld mit denselben runden Ecken wie Knöpfe, Fokusrand in der Akzentfarbe.
pub fn eingabe(_theme: &Theme, status: text_input::Status) -> text_input::Style {
    let rand = match status {
        text_input::Status::Focused { .. } => (farben::AKZENT, 2.0),
        text_input::Status::Hovered => (farben::GEDAEMPFT, 1.0),
        _ => (farben::RAND, 1.0),
    };
    text_input::Style {
        background: Background::Color(farben::KARTE),
        border: Border {
            color: rand.0,
            width: rand.1,
            radius: 10.0.into(),
        },
        icon: farben::GEDAEMPFT,
        placeholder: farben::GEDAEMPFT,
        value: farben::TEXT,
        selection: farben::AKZENT_HELL,
    }
}

/// Halbfette Schrift für Seitentitel.
pub const FETT: iced::Font = iced::Font {
    weight: iced::font::Weight::Semibold,
    ..iced::Font::DEFAULT
};
