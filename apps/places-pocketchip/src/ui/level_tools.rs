use std::sync::LazyLock;

use qrcode::{Color, QrCode};

use super::{add_rect, draw_legend, draw_text, row_y, text_width};
use crate::{game::AppState, render::Vertex};

const NOTES: &str = include_str!(concat!(env!("OUT_DIR"), "/release-notes.txt"));
const NOTES_VISIBLE: usize = 13;
const EDITOR_LINK: &str = "github.com/csd113/Vitrallis-Apps/releases";
const BUILD_GUIDE_LEFT: f32 = 34.0;
const BUILD_LINK_SCALE: f32 = 0.8;
const QR_RIGHT: f32 = 441.0;
const QR_MAX_WIDTH: f32 = 140.0;
const ACCENT: [f32; 3] = [0.98, 0.91, 0.54];
const PAPER: [f32; 3] = [0.89, 0.91, 0.84];
const DIM: [f32; 3] = [0.65, 0.76, 0.68];
const ERROR: [f32; 3] = [1.0, 0.65, 0.50];

#[derive(PartialEq, Eq)]
enum NoteStyle {
    Heading,
    Section,
    Bullet,
    Text,
    Space,
}

struct NoteLine {
    text: String,
    style: NoteStyle,
}

static NOTE_LINES: LazyLock<Vec<NoteLine>> = LazyLock::new(|| {
    let mut notes = Vec::new();
    for line in NOTES.lines() {
        let (style, text, width) = note_line(line);
        if style == NoteStyle::Space {
            notes.push(NoteLine {
                text: String::new(),
                style,
            });
            continue;
        }
        for (i, text) in wrap(text, width).into_iter().enumerate() {
            let note_style = match style {
                NoteStyle::Heading => NoteStyle::Heading,
                NoteStyle::Section => NoteStyle::Section,
                NoteStyle::Bullet if i == 0 => NoteStyle::Bullet,
                NoteStyle::Bullet | NoteStyle::Text | NoteStyle::Space => NoteStyle::Text,
            };
            notes.push(NoteLine {
                text,
                style: note_style,
            });
        }
    }
    notes
});

fn note_line(line: &str) -> (NoteStyle, &str, usize) {
    for (prefix, style, width) in [
        ("### ", NoteStyle::Section, 49),
        ("## ", NoteStyle::Heading, 40),
        ("- ", NoteStyle::Bullet, 45),
    ] {
        if let Some(value) = line.strip_prefix(prefix) {
            return (style, value, width);
        }
    }
    if line.is_empty() {
        (NoteStyle::Space, "", 49)
    } else {
        (NoteStyle::Text, line.trim(), 45)
    }
}

fn wrap(text: &str, limit: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let word_len = word.chars().count();
        if !line.is_empty()
            && line
                .chars()
                .count()
                .saturating_add(word_len.saturating_add(1))
                > limit
        {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        for ch in word.chars() {
            if line.chars().count() >= limit {
                lines.push(std::mem::take(&mut line));
            }
            line.push(ch);
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

pub fn scroll_notes(offset: usize, up: bool) -> usize {
    if up {
        offset.saturating_sub(1)
    } else {
        offset
            .saturating_add(1)
            .min(NOTE_LINES.len().saturating_sub(NOTES_VISIBLE))
    }
}

fn panel(vertices: &mut Vec<Vertex>, title: &str) {
    add_rect(vertices, 14.0, 13.0, 466.0, 259.0, [0.06, 0.09, 0.075]);
    add_rect(vertices, 20.0, 19.0, 460.0, 253.0, [0.13, 0.17, 0.14]);
    draw_text(vertices, title, 33.0, 30.0, 1.65, ACCENT);
    add_rect(vertices, 33.0, 51.0, 447.0, 52.0, [0.42, 0.52, 0.38]);
}

fn note_geometry(vertices: &mut Vec<Vertex>, offset: usize) {
    panel(vertices, "What's New");
    for (i, line) in NOTE_LINES
        .iter()
        .skip(offset)
        .take(NOTES_VISIBLE)
        .enumerate()
    {
        let y = row_y(i, 13.0, 59.0);
        let (x, size, color) = match line.style {
            NoteStyle::Heading => (34.0, 1.19, ACCENT),
            NoteStyle::Section => (34.0, 1.0, DIM),
            NoteStyle::Bullet => {
                draw_text(vertices, "-", 36.0, y, 1.0, ACCENT);
                (53.0, 1.0, PAPER)
            }
            NoteStyle::Text => (53.0, 1.0, PAPER),
            NoteStyle::Space => continue,
        };
        draw_text(vertices, &line.text, x, y, size, color);
    }
    let progress = format!(
        "{}/{}",
        offset.saturating_add(1),
        NOTE_LINES
            .len()
            .saturating_sub(NOTES_VISIBLE)
            .saturating_add(1)
    );
    draw_text(
        vertices,
        &progress,
        447.0 - text_width(&progress, 0.85),
        235.0,
        0.85,
        DIM,
    );
    draw_legend(vertices, "W/S: Scroll    ESC: Back", 20.0, 460.0, 235.0);
}

fn qr(vertices: &mut Vec<Vertex>, content: &str) {
    let Ok(code) = QrCode::new(content.as_bytes()) else {
        return;
    };
    let Ok(side) = u16::try_from(code.width().saturating_add(8)) else {
        return;
    };
    let module = (QR_MAX_WIDTH / f32::from(side)).floor();
    if module < 2.0 {
        return;
    }
    let extent = module * f32::from(side);
    let x0 = QR_RIGHT - extent;
    let y0 = 66.0;
    add_rect(vertices, x0, y0, x0 + extent, y0 + extent, [1.0; 3]);
    for (row, pixels) in code.to_colors().chunks(code.width()).enumerate() {
        let y = row_y(row.saturating_add(4), module, y0);
        for (column, color) in pixels.iter().enumerate() {
            if *color == Color::Dark {
                let x = row_y(column.saturating_add(4), module, x0);
                add_rect(vertices, x, y, x + module, y + module, [0.0; 3]);
            }
        }
    }
}

fn build_geometry(vertices: &mut Vec<Vertex>) {
    panel(vertices, "Build Level");
    draw_text(
        vertices,
        EDITOR_LINK,
        BUILD_GUIDE_LEFT,
        66.0,
        BUILD_LINK_SCALE,
        ACCENT,
    );
    for (i, line) in [
        "On a phone or computer:",
        "1. Download the level editor HTML.",
        "2. Open it in a web browser.",
        "3. Build, check and export JSON.",
        "",
        "Already on the same Wi-Fi?",
        "Import Level also offers the editor.",
        "No Internet needed on that page.",
    ]
    .iter()
    .enumerate()
    {
        draw_text(vertices, line, 34.0, row_y(i, 14.0, 86.0), 0.9, PAPER);
    }
    qr(vertices, &format!("https://{EDITOR_LINK}"));
    draw_legend(vertices, "ESC: Back", 20.0, 460.0, 235.0);
}

fn import_geometry(vertices: &mut Vec<Vertex>, ui: &super::UiState) {
    panel(vertices, "Import Level");
    if let Some(url) = ui.import_url.as_deref() {
        draw_text(
            vertices,
            "Open or scan from the same Wi-Fi.",
            34.0,
            66.0,
            0.93,
            PAPER,
        );
        for (i, line) in wrap(url, 34).iter().enumerate() {
            draw_text(vertices, line, 34.0, row_y(i, 14.0, 85.0), 0.93, ACCENT);
        }
        qr(vertices, url);
    }
    let width = if ui.import_url.is_some() { 32 } else { 52 };
    let start_y = if ui.import_url.is_some() { 121.0 } else { 68.0 };
    if let Some(message) = ui.status_message.as_deref() {
        let color = if ui.status_is_error { ERROR } else { PAPER };
        for (i, line) in wrap(message, width).iter().take(5).enumerate() {
            draw_text(vertices, line, 34.0, row_y(i, 13.0, start_y), 0.92, color);
        }
    }
    draw_text(
        vertices,
        "Offline: copy JSON into AppData/import/.",
        34.0,
        200.0,
        0.9,
        DIM,
    );
    draw_text(
        vertices,
        "Then choose Level Select > Import Levels.",
        34.0,
        213.0,
        0.9,
        DIM,
    );
    let hint = if ui.import_succeeded {
        "ENTER: Level Select   ESC: Back"
    } else {
        "ESC: Back / Cancel"
    };
    draw_legend(vertices, hint, 20.0, 460.0, 235.0);
}

pub(super) fn geometry(vertices: &mut Vec<Vertex>, state: AppState, ui: &super::UiState) {
    match state {
        AppState::BuildLevel => build_geometry(vertices),
        AppState::ImportLevel => import_geometry(vertices, ui),
        AppState::WhatsNew => note_geometry(vertices, ui.release_scroll),
        AppState::Playing
        | AppState::MainMenu
        | AppState::LevelSelect
        | AppState::Settings
        | AppState::Paused
        | AppState::PauseSettings => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn build_link_leaves_room_for_the_qr_quiet_zone() {
        assert!(
            BUILD_GUIDE_LEFT + text_width(EDITOR_LINK, BUILD_LINK_SCALE) < QR_RIGHT - QR_MAX_WIDTH
        );
        assert!(QrCode::new(format!("https://{EDITOR_LINK}")).is_ok());
    }

    #[test]
    fn notes_start_with_current_version_scroll_and_fit_at_every_offset() {
        assert!(
            NOTE_LINES
                .first()
                .is_some_and(|line| line.text.starts_with(env!("CARGO_PKG_VERSION")))
        );
        let mut offset = 0;
        loop {
            let mut vertices = Vec::new();
            note_geometry(&mut vertices, offset);
            assert!(vertices.iter().all(|v| v.pos[0] >= 0.0
                && v.pos[0] <= 480.0
                && v.pos[1] >= 0.0
                && v.pos[1] <= 272.0));
            let next = scroll_notes(offset, false);
            if next == offset {
                break;
            }
            assert_eq!(scroll_notes(next, true), offset);
            offset = next;
        }
        assert!(offset > 0);
    }
}
