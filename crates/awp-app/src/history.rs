use crate::place::{CenterTab, Pane, Section};
use awp_core::{AnyEntityId, FileId};
use awp_ui::Cursor;

const LONGEST: usize = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opened {
    Nothing,
    Entity(AnyEntityId),
    Document(FileId),
    Harness(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Point {
    pub section: Section,
    pub tab: CenterTab,
    pub opened: Opened,
    pub harness: Option<String>,
    pub row: Option<String>,
    pub list: Cursor,
    pub file: Option<FileId>,
    pub pane: Pane,
}

impl Point {
    fn is_same_page(&self, other: &Self) -> bool {
        let shows_file = self.tab.shows_source();
        self.section == other.section
            && self.tab == other.tab
            && self.opened == other.opened
            && (!shows_file || self.file == other.file)
    }
}

#[derive(Debug, Clone, Default)]
pub struct History {
    back: Vec<Point>,
    forward: Vec<Point>,
}

impl History {
    pub fn left(&mut self, before: Point, after: &Point) {
        if before.is_same_page(after) {
            return;
        }
        self.forward.clear();
        self.back.push(before);
        if self.back.len() > LONGEST {
            self.back.remove(0);
        }
    }

    pub fn can_travel(&self, is_forward: bool) -> bool {
        match is_forward {
            true => !self.forward.is_empty(),
            false => !self.back.is_empty(),
        }
    }

    pub fn travel(
        &mut self,
        here: Point,
        is_forward: bool,
        exists: impl Fn(&Point) -> bool,
    ) -> Option<Point> {
        let (from, to) = match is_forward {
            true => (&mut self.forward, &mut self.back),
            false => (&mut self.back, &mut self.forward),
        };
        while let Some(point) = from.pop() {
            if exists(&point) {
                to.push(here);
                return Some(point);
            }
        }
        None
    }
}
