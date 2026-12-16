//! Linux bridge to the installed vibez release. All transport is scoped to
//! vibez's exact MPRIS identity. Never read its credentials or scrape its TUI.
use anyhow::Result;

#[cfg(target_os = "linux")]
mod linux {
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    use anyhow::{bail, Context, Result};
    use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
    use ratatui::style::{Color, Style};
    use ratatui::text::{Line, Span};
    use ratatui::widgets::{Block, Borders, Paragraph, Wrap};

    const PLAYER: &str = "vibez";
    const SESSION: &str = "drift-plus-vibez";

    #[derive(Debug, Clone, Copy)]
    enum Action { Toggle, Next, Previous, SeekForward, SeekBack, Shuffle, Repeat }

    impl Action {
        fn args(self) -> &'static [&'static str] {
            match self {
                Self::Toggle => &["play-pause"],
                Self::Next => &["next"],
                Self::Previous => &["previous"],
                Self::SeekForward => &["position", "10+"],
                Self::SeekBack => &["position", "10-"],
                Self::Shuffle => &["shuffle", "Toggle"],
                Self::Repeat => &["loop", "Playlist"],
            }
        }
    }

    fn command(args: &[&str]) -> Command {
        let mut command = Command::new("playerctl");
        command.args(["--player", PLAYER]).args(args).stdin(Stdio::null());
        command
    }

    fn playerctl(args: &[&str]) -> Result<String> {
        let mut command = command(args);
        let output = crate::player::output_with_timeout(&mut command, Duration::from_secs(2))
            .context("Cannot run playerctl; install it with sudo pacman -S playerctl")?;
        if !output.status.success() {
            bail!("Vibez command failed. Ensure vibez is running in the same desktop session and supports MPRIS.");
        }
        Ok(clean_text(&String::from_utf8_lossy(&output.stdout)))
    }

    fn clean_text(text: &str) -> String {
        text.chars().filter(|c| !c.is_control() || *c == '\n').take(4096).collect::<String>().trim().into()
    }

    fn snapshot() -> Result<String> {
        playerctl(&["metadata", "--format", "{{status}}\n\n{{title}}\n{{artist}}\n{{album}}\n\nShuffle: {{shuffle}} · Repeat: {{loop}}"])
    }

    fn next_repeat(current: &str) -> &str {
        match current {
            "None" => "Playlist", "Playlist" => "Track", _ => "None",
        }
    }

    fn repeat() -> Result<()> {
        let current = playerctl(&["loop"])?;
        playerctl(&["loop", next_repeat(&current)]).map(|_| ())
    }

    pub fn start() -> Result<()> {
        if playerctl(&["status"]).is_ok() {
            println!("Vibez is already available. Run drift-plus apple to connect.");
            return Ok(());
        }
        // tmux supplies a PTY; vibez is an interactive application, not a daemon.
        // Separate arguments avoid building a shell command from user input.
        let mut command = Command::new("tmux");
        command.args(["new-session", "-d", "-s", SESSION, "--", "vibez", "--no-update"])
            .stdin(Stdio::null());
        let output = crate::player::output_with_timeout(&mut command, Duration::from_secs(3))
            .context("Cannot start tmux; install with sudo pacman -S tmux, or run vibez in another terminal")?;
        if !output.status.success() {
            bail!("Could not create the vibez tmux session. It may already exist; try tmux attach -t drift-plus-vibez. No session was killed.");
        }
        println!("Started vibez in tmux session {SESSION}.\nRun tmux attach -t {SESSION} to sign in/select music.\nDetach with Ctrl+b then d; run drift-plus apple to control playback.\nTo quit vibez, use :q in its own UI. Drift+ never kills an existing player.");
        Ok(())
    }

    fn attach() -> Result<()> {
        let status = Command::new("tmux").args(["attach-session", "-t", SESSION]).status()
            .context("Cannot attach to tmux; use vibez in its original terminal instead")?;
        if !status.success() { bail!("No managed vibez session; run drift-plus apple start first, or use the terminal where vibez is running"); }
        Ok(())
    }

    pub fn run() -> Result<()> {
        let mut terminal = ratatui::try_init()?;
        struct Restore;
        impl Drop for Restore { fn drop(&mut self) { ratatui::restore(); } }
        let _restore = Restore;
        let mut now = String::new();
        let mut message = String::new();
        let mut refresh = Instant::now();
        loop {
            if Instant::now() >= refresh {
                now = match snapshot() {
                    Ok(value) => value,
                    Err(_) => "Not connected to vibez.\n\nRun vibez in another terminal, or use:\ndrift-plus apple start\n\nChoose music in vibez first. No developer token is needed in Drift+.".into(),
                };
                refresh = Instant::now() + Duration::from_secs(1);
            }
            terminal.draw(|f| {
                let mut lines = vec![
                    Line::styled(" Apple Music · vibez playback bridge", Style::new().fg(Color::Cyan)),
                    Line::from(""),
                ];
                lines.extend(now.lines().map(|line| Line::from(format!(" {line}"))));
                lines.extend([
                    Line::from(""),
                    Line::from(" Space play/pause · n next · p previous · ←/→ seek 10s"),
                    Line::from(" s shuffle · r repeat · b open managed vibez session · q leave"),
                    Line::from(""),
                    Line::from(" Search, library, queue editing and volume: use vibez's own UI."),
                    Line::from(" This bridge does not expose a shared catalog/queue yet."),
                    Line::from(" Leaving Drift+ keeps vibez playing."),
                    Line::from(""),
                    Line::from(Span::styled(format!(" {message}"), Style::new().fg(Color::Yellow))),
                ]);
                f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false })
                    .block(Block::default().borders(Borders::ALL).title(" Drift+ ")), f.area());
            })?;
            if !event::poll(Duration::from_millis(100))? { continue; }
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Release { continue; }
                let action = match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                    KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => return Ok(()),
                    KeyCode::Char('b') => {
                        ratatui::restore();
                        let result = attach();
                        terminal = ratatui::try_init()?;
                        message = result.err().map(|e| e.to_string()).unwrap_or_default();
                        refresh = Instant::now();
                        continue;
                    }
                    KeyCode::Char(' ') => Some(Action::Toggle),
                    KeyCode::Char('n') => Some(Action::Next),
                    KeyCode::Char('p') => Some(Action::Previous),
                    KeyCode::Right => Some(Action::SeekForward),
                    KeyCode::Left => Some(Action::SeekBack),
                    KeyCode::Char('s') => Some(Action::Shuffle),
                    KeyCode::Char('r') => Some(Action::Repeat),
                    KeyCode::Char('-' | '+' | '=') => {
                        message = "Vibez MPRIS volume is read-only; change volume in vibez or your desktop mixer.".into();
                        None
                    }
                    _ => None,
                };
                if let Some(action) = action {
                    let result = if matches!(action, Action::Repeat) { repeat() }
                        else { playerctl(action.args()).map(|_| ()) };
                    message = result.err().map(|e| e.to_string()).unwrap_or_default();
                    refresh = Instant::now();
                }
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn repeat_cycles_without_changing_queue_order() {
            assert_eq!(next_repeat("None"), "Playlist");
            assert_eq!(next_repeat("Playlist"), "Track");
            assert_eq!(next_repeat("Track"), "None");
        }
        #[test]
        fn controls_are_fixed_and_scoped_only_to_vibez() {
            let command = command(Action::Toggle.args());
            let args: Vec<_> = command.get_args().map(|arg| arg.to_str().unwrap()).collect();
            assert_eq!(args, ["--player", "vibez", "play-pause"]);
            assert_eq!(PLAYER, "vibez");
            assert_eq!(Action::SeekBack.args(), ["position", "10-"]);
            assert_eq!(Action::Shuffle.args(), ["shuffle", "Toggle"]);
            assert_eq!(Action::Next.args(), ["next"]);
        }
        #[test]
        fn metadata_strips_control_characters_and_bounds_size() {
            let value = clean_text("Title\u{1b}\u{7}\r\nArtist");
            assert_eq!(value, "Title\nArtist");
            assert_eq!(clean_text(&"x".repeat(10000)).len(), 4096);
        }
    }
}

pub fn run(start: bool) -> Result<()> {
    #[cfg(target_os = "linux")]
    { if start { linux::start() } else { linux::run() } }
    #[cfg(not(target_os = "linux"))]
    { let _ = start; anyhow::bail!("The vibez MPRIS helper bridge currently supports Linux only") }
}
