//! Session provider selection. Apple IDs and credentials must never enter the
//! YouTube queue/player until a provider-aware playback boundary is available.
use anyhow::Result;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::widgets::{Block, Borders, Paragraph};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    YouTube,
    Apple,
}

pub fn take_provider(args: &mut Vec<String>) -> Option<Provider> {
    let provider = match args.first().map(String::as_str) {
        Some("youtube") => Provider::YouTube,
        Some("apple") => Provider::Apple,
        _ => return None,
    };
    args.remove(0);
    Some(provider)
}

pub fn choose() -> Result<Option<Provider>> {
    let mut terminal = ratatui::try_init()?;
    // Restore even when drawing or reading an event fails.
    struct Restore;
    impl Drop for Restore {
        fn drop(&mut self) { ratatui::restore(); }
    }
    let _restore = Restore;
    let mut apple = false;
    loop {
        terminal.draw(|f| {
            let lines = format!(
                "\n  {} YouTube\n  {} Apple Music (experimental: auth/catalog only)\n\n  ↑/↓ select · Enter launch · Esc quit",
                if apple { " " } else { "❯" }, if apple { "❯" } else { " " },
            );
            f.render_widget(Paragraph::new(lines).block(Block::default()
                .borders(Borders::ALL).title(" Drift+ · Choose provider ")), f.area());
        })?;
        if let Event::Key(key) = event::read()? {
            if key.kind == KeyEventKind::Release { continue; }
            match key.code {
                KeyCode::Up | KeyCode::Down | KeyCode::Char('j' | 'k') => apple = !apple,
                KeyCode::Enter => return Ok(Some(if apple { Provider::Apple } else { Provider::YouTube })),
                KeyCode::Esc | KeyCode::Char('q') => return Ok(None),
                KeyCode::Char('c') if key.modifiers.contains(event::KeyModifiers::CONTROL) => return Ok(None),
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_provider_preserves_remaining_arguments() {
        let mut args = vec!["apple".into(), "search".into(), "Drake".into()];
        assert_eq!(take_provider(&mut args), Some(Provider::Apple));
        assert_eq!(args, ["search", "Drake"]);
        let mut query = vec!["ordinary".into(), "search".into()];
        assert_eq!(take_provider(&mut query), None);
        assert_eq!(query.len(), 2);
    }
}
