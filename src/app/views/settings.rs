use ratatui::{
    Frame,
    layout::Rect,
    text::{Line, Span},
    widgets::{Block, List, ListState, Padding},
};

use crate::app::{
    actions::Action,
    keymap::Key,
    settings::{BackgroundFps, BackgroundRendering, PerformanceSettings, VisualizerMode},
    theme::theme,
};

#[derive(Default)]
pub struct SettingsView {
    selected: usize,
}

impl SettingsView {
    pub fn handle_key(&mut self, key: &Key, mut settings: PerformanceSettings) -> Action {
        let offset = match key {
            Key::Up | Key::Down | Key::Char('k' | 'j') => {
                let delta = if matches!(key, Key::Up | Key::Char('k')) {
                    3
                } else {
                    1
                };
                self.selected = (self.selected + delta) % 4;
                return Action::Redraw;
            }
            Key::Left | Key::Char('h') => -1,
            Key::Right | Key::Char('l') | Key::Enter => 1,
            _ => return Action::None,
        };

        match self.selected {
            0 => {
                settings.background_rendering = cycle(
                    BackgroundRendering::OPTIONS,
                    settings.background_rendering,
                    offset,
                )
            }
            1 => {
                settings.background_fps =
                    cycle(BackgroundFps::OPTIONS, settings.background_fps, offset)
            }
            2 => {
                settings.visualizer = cycle(
                    [VisualizerMode::Classic, VisualizerMode::AudioReactive],
                    settings.visualizer,
                    offset,
                )
            }
            _ => {
                settings.sensitivity =
                    (i32::from(settings.sensitivity) + 5 * offset).clamp(0, 100) as u8
            }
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
            Line::from(format!(
                "Visualizer: {}",
                match settings.visualizer {
                    VisualizerMode::Classic => "Classic",
                    VisualizerMode::AudioReactive => "Audio Reactive",
                }
            )),
            Line::from(format!(
                "Sensitivity (Audio Reactive): {}%",
                settings.sensitivity
            )),
            Line::default(),
            Line::styled("↑/↓ Select  ←/→ Change", colors.muted),
        ])
        .block(block)
        .highlight_style(colors.selected)
        .highlight_symbol("› ");

        let mut selection = ListState::default().with_selected(Some(self.selected));
        frame.render_stateful_widget(list, area, &mut selection);
    }
}

fn cycle<T: Copy + PartialEq, const N: usize>(options: [T; N], value: T, offset: i32) -> T {
    let index = options
        .iter()
        .position(|option| *option == value)
        .unwrap_or(0);
    options[(index as i32 + offset).rem_euclid(N as i32) as usize]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visualizer_controls_wrap_and_clamp() {
        let mut view = SettingsView::default();
        let mut settings = PerformanceSettings::default();
        let mut press = |key| {
            if let Action::SetPerformance(next) = view.handle_key(&key, settings) {
                settings = next;
            }
            settings
        };
        press(Key::Up);
        for _ in 0..12 {
            press(Key::Right);
        }
        assert_eq!(press(Key::Right).sensitivity, 100);
        for _ in 0..22 {
            press(Key::Left);
        }
        assert_eq!(press(Key::Left).sensitivity, 0);
        press(Key::Up);
        assert_eq!(press(Key::Left).visualizer, VisualizerMode::AudioReactive);
        assert_eq!(press(Key::Right).visualizer, VisualizerMode::Classic);
    }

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
