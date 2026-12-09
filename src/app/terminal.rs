use std::{
    ops::{Deref, DerefMut},
    time::Duration,
};

use color_eyre::eyre::Result;
use crossterm::event::EventStream;
use futures::StreamExt;
use ratatui::crossterm::{
    cursor,
    event::{
        DisableBracketedPaste, DisableFocusChange, DisableMouseCapture, EnableBracketedPaste,
        EnableFocusChange, EnableMouseCapture, Event as CrosstermEvent, KeyEvent, KeyEventKind,
        MouseEvent,
    },
    terminal::{EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{backend::CrosstermBackend as Backend, crossterm};

#[derive(Clone, Debug)]
pub enum TerminalEvent {
    Closed,
    FocusGained,
    FocusLost,
    Paste(String),
    Key(KeyEvent),
    Mouse(MouseEvent),
    Resize(u16, u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TickRate {
    High,
    Animation,
    Normal,
}

impl TickRate {
    pub fn as_duration(self) -> Duration {
        match self {
            TickRate::High => Duration::from_millis(16),
            TickRate::Animation => Duration::from_millis(16),
            TickRate::Normal => Duration::from_millis(50),
        }
    }
}

pub struct Terminal {
    pub terminal: ratatui::Terminal<Backend<std::io::Stdout>>,
    reader: EventStream,
    pub mouse: bool,
    pub paste: bool,
}

impl Terminal {
    pub fn new() -> Result<Self> {
        let terminal = ratatui::Terminal::new(Backend::new(std::io::stdout()))?;
        let mouse = false;
        let paste = false;

        Ok(Self {
            terminal,
            reader: EventStream::new(),
            mouse,
            paste,
        })
    }

    pub fn mouse(mut self, mouse: bool) -> Self {
        self.mouse = mouse;
        self
    }

    #[allow(dead_code)]
    pub fn paste(mut self, paste: bool) -> Self {
        self.paste = paste;
        self
    }

    pub fn init(&mut self) -> Result<()> {
        crossterm::terminal::enable_raw_mode()?;
        crossterm::execute!(std::io::stdout(), EnterAlternateScreen, cursor::Hide)?;
        if self.mouse {
            crossterm::execute!(std::io::stdout(), EnableMouseCapture)?;
        }
        if self.paste {
            crossterm::execute!(std::io::stdout(), EnableBracketedPaste)?;
        }
        crossterm::execute!(std::io::stdout(), EnableFocusChange)?;
        Ok(())
    }

    pub fn exit(&mut self) -> Result<()> {
        if crossterm::terminal::is_raw_mode_enabled()? {
            self.flush()?;
            if self.paste {
                crossterm::execute!(std::io::stdout(), DisableBracketedPaste)?;
            }
            if self.mouse {
                crossterm::execute!(std::io::stdout(), DisableMouseCapture)?;
            }
            crossterm::execute!(std::io::stdout(), DisableFocusChange)?;
            Self::restore()?;
        }
        Ok(())
    }

    pub fn restore() -> Result<()> {
        crossterm::execute!(std::io::stdout(), LeaveAlternateScreen, cursor::Show)?;
        crossterm::terminal::disable_raw_mode()?;
        Ok(())
    }

    pub async fn next(&mut self) -> Result<TerminalEvent> {
        loop {
            let event = match self.reader.next().await {
                Some(Ok(event)) => event,
                Some(Err(error)) => return Err(error.into()),
                None => return Ok(TerminalEvent::Closed),
            };
            let event = match event {
                CrosstermEvent::Key(key) if key.kind == KeyEventKind::Press => {
                    TerminalEvent::Key(key)
                }
                CrosstermEvent::Mouse(mouse) => TerminalEvent::Mouse(mouse),
                CrosstermEvent::Resize(x, y) => TerminalEvent::Resize(x, y),
                CrosstermEvent::FocusLost => TerminalEvent::FocusLost,
                CrosstermEvent::FocusGained => TerminalEvent::FocusGained,
                CrosstermEvent::Paste(text) => TerminalEvent::Paste(text),
                _ => continue,
            };
            return Ok(event);
        }
    }
}

impl Deref for Terminal {
    type Target = ratatui::Terminal<Backend<std::io::Stdout>>;

    fn deref(&self) -> &Self::Target {
        &self.terminal
    }
}

impl DerefMut for Terminal {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.terminal
    }
}

impl Drop for Terminal {
    fn drop(&mut self) {
        let _ = self.exit();
    }
}
