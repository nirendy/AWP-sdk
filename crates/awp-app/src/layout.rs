use crate::place::Pane;

const NARROW: f32 = 900.0;
const WIDE: f32 = 1200.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Showing {
    Docked,
    Drawer,
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    pub width: f32,
    sidebar: bool,
    inspector: bool,
    drawer: Option<Pane>,
}

impl Default for Layout {
    fn default() -> Self {
        Self {
            width: WIDE,
            sidebar: true,
            inspector: true,
            drawer: None,
        }
    }
}

impl Layout {
    pub fn is_narrow(&self) -> bool {
        self.width < NARROW
    }

    pub fn can_dock(&self, pane: Pane) -> bool {
        match pane {
            Pane::Sidebar => self.width >= NARROW,
            Pane::Workbench => true,
            Pane::Inspector => self.width >= WIDE,
        }
    }

    pub fn showing(&self, pane: Pane) -> Showing {
        let is_wanted = match pane {
            Pane::Sidebar => self.sidebar,
            Pane::Workbench => true,
            Pane::Inspector => self.inspector,
        };
        match (self.can_dock(pane), is_wanted) {
            (true, true) => Showing::Docked,
            (false, _) if self.drawer == Some(pane) => Showing::Drawer,
            _ => Showing::Hidden,
        }
    }

    pub fn show(&mut self, pane: Pane) {
        if !self.can_dock(pane) {
            self.drawer = Some(pane);
            return;
        }
        match pane {
            Pane::Sidebar => self.sidebar = true,
            Pane::Workbench => {}
            Pane::Inspector => self.inspector = true,
        }
    }

    pub fn hide(&mut self, pane: Pane) {
        if self.drawer == Some(pane) {
            self.drawer = None;
        }
        if self.can_dock(pane) {
            match pane {
                Pane::Sidebar => self.sidebar = false,
                Pane::Workbench => {}
                Pane::Inspector => self.inspector = false,
            }
        }
    }

    pub fn close_drawer(&mut self) -> bool {
        let drawer = self.drawer.filter(|pane| !self.can_dock(*pane));
        self.drawer = None;
        drawer.is_some()
    }

    pub fn next(&self, from: Pane, is_forward: bool) -> Pane {
        let count = Pane::ALL.len();
        let here = from as usize;
        let mut places = (1..count).map(|step| match is_forward {
            true => (here + step) % count,
            false => (here + count - step) % count,
        });
        let found = places.find(|place| self.showing(Pane::ALL[*place]) != Showing::Hidden);
        found.map_or(from, |place| Pane::ALL[place])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_zoomed_window_keeps_side_panes_closed_until_they_are_asked_for() {
        let mut layout = Layout {
            width: 760.0,
            ..Layout::default()
        };
        for pane in [Pane::Sidebar, Pane::Inspector] {
            assert_eq!(layout.showing(pane), Showing::Hidden);
            layout.show(pane);
            assert_eq!(layout.showing(pane), Showing::Drawer);
        }
        assert_eq!(layout.showing(Pane::Sidebar), Showing::Hidden);
        assert!(layout.close_drawer());
        assert_eq!(layout.next(Pane::Workbench, true), Pane::Workbench);
        layout.width = 1440.0;
        assert_eq!(layout.next(Pane::Workbench, true), Pane::Inspector);
        layout.hide(Pane::Inspector);
        assert_eq!(layout.next(Pane::Workbench, true), Pane::Sidebar);
    }
}
