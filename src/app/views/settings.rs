use ratatui::{
    Frame,
    layout::Rect,
    text::{Line, Span},
    widgets::{Block, List, ListState, Padding},
};

use crate::app::{
    actions::Action,
    keymap::Key,
    settings::{BackgroundFps, BackgroundRendering, PerformanceSettings},
    theme::theme,
};

#[derive(Default)]
pub struct SettingsView {
    fps_selected: bool,
}

impl SettingsView {
    pub fn handle_key(&mut self, key: &Key, mut settings: PerformanceSettings) -> Action {
        let offset = match key {
            Key::Up | Key::Down | Key::Char('k' | 'j') => {
                self.fps_selected = !self.fps_selected;
                return Action::Redraw;
            }
            Key::Left | Key::Char('h') => -1,
            Key::Right | Key::Char('l') | Key::Enter => 1,
            _ => return Action::None,
        };

        if self.fps_selected {
            settings.background_fps =
                cycle(BackgroundFps::OPTIONS, settings.background_fps, offset);
        } else {
            settings.background_rendering = cycle(
                BackgroundRendering::OPTIONS,
                settings.background_rendering,
                offset,
            );
        }
        Action::SetPerformance(settings)
    }

    pub fn view(&self, frame: &mut Frame, area: Rect, settings: PerformanceSettings) {
        let colors = theme();
        let block = Block::default()
            .title(Span::styled("Performance", colors.selected))
            .padding(Padding::new(2, 1, 1, 0));
        let list = List::new([
            Line::from(format!(
                "Background rendering: {}",
                match settings.background_rendering {
                    BackgroundRendering::PowerSaving => "Power saving (10 FPS)",
                    mode => mode.label(),
                }
            )),
            Line::from(format!(
                "Background FPS (Always active): {} FPS",
                settings.background_fps.value()
            )),
            Line::default(),
            Line::styled("↑/↓ Select  ←/→ Change", colors.muted),
        ])
        .block(block)
        .highlight_style(colors.selected)
        .highlight_symbol("› ");

        let mut selection =
            ListState::default().with_selected(Some(usize::from(self.fps_selected)));
        frame.render_stateful_widget(list, area, &mut selection);
    }
}

fn cycle<T: Copy + PartialEq>(options: [T; 3], value: T, offset: i32) -> T {
    let index = options
        .iter()
        .position(|option| *option == value)
        .unwrap_or(0);
    options[(index as i32 + offset).rem_euclid(3) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyboard_cycles_both_settings_in_both_directions() {
        let mut view = SettingsView::default();
        let defaults = PerformanceSettings::default();
        let Action::SetPerformance(settings) = view.handle_key(&Key::Left, defaults) else {
            panic!("expected a mode change");
        };
        assert_eq!(
            settings.background_rendering,
            BackgroundRendering::FocusedOnly
        );

        assert!(matches!(
            view.handle_key(&Key::Down, settings),
            Action::Redraw
        ));
        let Action::SetPerformance(settings) = view.handle_key(&Key::Enter, settings) else {
            panic!("expected an FPS change");
        };
        assert_eq!(settings.background_fps, BackgroundFps::Fps60);
        let Action::SetPerformance(settings) = view.handle_key(&Key::Right, settings) else {
            panic!("expected an FPS change");
        };
        assert_eq!(settings.background_fps, BackgroundFps::Fps15);
    }
}
