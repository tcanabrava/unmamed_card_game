use crossterm::cursor;
use crossterm::event::{
    self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers,
    MouseButton, MouseEventKind,
};
use crossterm::{execute, terminal};
use std::io;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TravelAction {
    Advance,
    Rest,
    Route,
    Quit,
    Redraw,
}

use TravelAction::{Advance, Redraw, Rest, Route};

const BUTTONS: [(&str, TravelAction); 3] = [
    ("[Enter] Advance", Advance),
    ("[R] Rest", Rest),
    ("[M] Route", Route),
];
const SEPARATOR: &str = " / ";

pub(crate) fn controls() -> String {
    BUTTONS.map(|(label, _)| label).join(SEPARATOR)
}

pub(crate) fn fits(next: &str, controls: &str) -> bool {
    terminal::size().is_ok_and(|(width, height)| {
        height >= 2 && usize::from(width) > next.chars().count().max(controls.len() + 2)
    })
}

/// Read keyboard and mouse events while the terminal is at the end of the travel prompt.
/// A terminal that cannot report its cursor position can use the regular line prompt.
pub(crate) fn read(next: &str) -> io::Result<Option<TravelAction>> {
    if terminal::enable_raw_mode().is_err() {
        return Ok(None);
    }
    let mut mode = MouseMode { capturing: false };
    let Ok((_, button_row)) = cursor::position() else {
        return Ok(None);
    };
    let Some(next_row) = button_row.checked_sub(1) else {
        return Ok(None);
    };
    mode.capturing = true;
    if execute!(io::stdout(), EnableMouseCapture).is_err() {
        return Ok(None);
    }

    let hit = |column, row| {
        let column = usize::from(column);
        if row == next_row && column < next.chars().count() {
            return Some(Advance);
        }
        if row == button_row {
            let mut start = 0;
            for (label, action) in BUTTONS {
                let end = start + label.len();
                if (start..end).contains(&column) {
                    return Some(action);
                }
                start = end + SEPARATOR.len();
            }
        }
        None
    };

    let mut pressed = None;
    loop {
        match event::read()? {
            Event::Key(key) if key.kind == KeyEventKind::Press => {
                let action = match key.code {
                    KeyCode::Enter => Advance,
                    KeyCode::Char('r' | 'R') => Rest,
                    KeyCode::Char('m' | 'M') => Route,
                    KeyCode::Char('q' | 'Q') => TravelAction::Quit,
                    KeyCode::Char('c' | 'd') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                        TravelAction::Quit
                    }
                    _ => continue,
                };
                return Ok(Some(action));
            }
            Event::Mouse(mouse) if mouse.kind == MouseEventKind::Down(MouseButton::Left) => {
                pressed = hit(mouse.column, mouse.row);
            }
            Event::Mouse(mouse) if mouse.kind == MouseEventKind::Up(MouseButton::Left) => {
                if let Some(action) = pressed.take()
                    && hit(mouse.column, mouse.row) == Some(action)
                {
                    return Ok(Some(action));
                }
            }
            Event::Resize(..) => return Ok(Some(Redraw)),
            _ => {}
        }
    }
}

struct MouseMode {
    capturing: bool,
}

impl Drop for MouseMode {
    fn drop(&mut self) {
        if self.capturing {
            let _ = execute!(io::stdout(), DisableMouseCapture);
        }
        let _ = terminal::disable_raw_mode();
    }
}
