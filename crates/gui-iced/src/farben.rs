// SPDX-License-Identifier: GPL-3.0-or-later
//! Farben der Eisscholle, abgestimmt auf die Landingpage (helle Gletscher-Palette).
//!
//! **Warum eine eigene Datei?** Steht ein Wert nur hier, ändert man ihn an einer
//! Stelle, und alle Seiten ziehen mit. Kontraste sind für normalen Text auf
//! mindestens 4,5:1 ausgelegt.

use iced::Color;

/// Fensterhintergrund hinter den Karten (`--nacht` hell).
pub const GRUND: Color = Color::from_rgb8(0xF3, 0xF8, 0xFB);
/// Hintergrund der Seitenleiste (`--tief` hell).
pub const SEITENLEISTE: Color = Color::from_rgb8(0xE6, 0xF0, 0xF6);
/// Hintergrund von Karten und aktiven Menüpunkten.
pub const KARTE: Color = Color::WHITE;
/// Rahmenlinie von Karten und Trennlinien (`--fjord` / `--rand`).
pub const RAND: Color = Color::from_rgb8(0xD3, 0xE2, 0xEC);
/// Haupttext (`--text` hell).
pub const TEXT: Color = Color::from_rgb8(0x10, 0x20, 0x2A);
/// Nebentext, Untertitel, Beschriftungen (`--leise` hell).
pub const GEDAEMPFT: Color = Color::from_rgb8(0x4A, 0x5F, 0x6C);
/// Akzentfarbe (Gletscherblau `--akzent`): Knöpfe, aktive Symbole.
pub const AKZENT: Color = Color::from_rgb8(0x1B, 0x6A, 0x9A);
/// Dunkleres Akzentblau beim Darüberfahren (`--eis2` hell).
pub const AKZENT_DUNKEL: Color = Color::from_rgb8(0x14, 0x55, 0x7D);
/// Heller Akzenthintergrund (Auswahl, Hover auf Umriss-Knöpfen).
pub const AKZENT_HELL: Color = Color::from_rgb8(0xDC, 0xEB, 0xF4);
/// Symbolfarbe „in Ordnung".
pub const OK: Color = Color::from_rgb8(0x1F, 0x7A, 0x55);
/// Heller Hintergrund für Status-Plakette „in Ordnung".
pub const OK_HELL: Color = Color::from_rgb8(0xE3, 0xF5, 0xEC);
/// Beschriftungsfarbe „in Ordnung" (dunkler als [`OK`], damit kleiner Text lesbar bleibt).
pub const OK_TEXT: Color = Color::from_rgb8(0x14, 0x5A, 0x3A);
/// Hintergrund für Hinweise, die Aufmerksamkeit brauchen.
pub const HINWEIS_HINTERGRUND: Color = Color::from_rgb8(0xFF, 0xF3, 0xDC);
/// Symbolfarbe der Warnung.
pub const HINWEIS_SYMBOL: Color = Color::from_rgb8(0x8A, 0x5A, 0x00);
/// Beschriftungsfarbe der Warnung.
pub const HINWEIS_TEXT: Color = Color::from_rgb8(0x7A, 0x4E, 0x00);
/// Fließtext innerhalb eines Hinweiskastens.
pub const HINWEIS_FLIESSTEXT: Color = Color::from_rgb8(0x3F, 0x2A, 0x00);
