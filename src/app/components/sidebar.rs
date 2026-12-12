use ratatui::{
    Frame,
    layout::Rect,
    style::Modifier,
    symbols::border,
    widgets::{Block, Borders, List, ListItem},
};

use crate::{app::actions::Route, app::theme::theme};

pub struct Sidebar {
    items: Vec<(&'static str, Route)>,
}

impl Sidebar {
    pub fn new(offline: bool, server: bool) -> Self {
        let mut items = vec![
            ("  Search", Route::Search),
            ("󰐻  My Wave", Route::Home),
            ("  My Favorites", Route::Liked),
            ("  Playlists", Route::Playlists),
            ("  Settings", Route::Settings),
            ("  Saved", Route::Saved),
        ];

        if offline || server {
            items
                .retain(|(_, route)| matches!(route, Route::Home | Route::Settings | Route::Saved));
        }
        if server {
            items.insert(0, ("󰒋  Server", Route::Server));
        }
        Self { items }
    }

    pub fn adjacent(&self, current: &Route, forward: bool) -> Route {
        let n = self.items.len();
        let index = self.items.iter().position(|(_, route)| route == current);
        let next = match (index, forward) {
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
            (None, true) => 0,
            (None, false) => n - 1,
        };
        self.items[next].1.clone()
    }

    pub fn view(
        &self,
        frame: &mut Frame,
        area: Rect,
        current_route: &Route,
        border_style: ratatui::style::Style,
    ) {
        let selected = theme().selected;
        let text_muted = theme().muted;
        let list_items: Vec<ListItem> = self
            .items
            .iter()
            .map(|(label, route)| {
                let style = if current_route == route {
                    selected.add_modifier(Modifier::BOLD)
                } else {
                    text_muted
                };
                ListItem::new(format!("  {}", label)).style(style)
            })
            .collect();

        let list = List::new(list_items).block(
            Block::default()
                .borders(Borders::ALL)
                .border_set(border::ROUNDED)
                .border_style(border_style)
                .title("yamusic")
                .title_alignment(ratatui::layout::Alignment::Center),
        );

        frame.render_widget(list, area);
    }
}
