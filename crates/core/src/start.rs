//! Start folders are an overlay on the flat pin list. An app is still a pin for
//! search, uninstall and old readers. No synthetic id is ever sent to a launcher.
use crate::{config::Bar, rect, Rect};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Folder {
    pub id: u32,
    pub name: String,
    pub apps: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tile<'a> {
    App(&'a str),
    Folder(&'a Folder),
}

/// A stable key for a grid visual, separate from the app launch id.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Pin {
    App(String),
    Folder(u32),
}

impl Tile<'_> {
    pub fn key(self) -> Pin {
        match self {
            Self::App(app) => Pin::App(app.into()),
            Self::Folder(f) => Pin::Folder(f.id),
        }
    }
}

/// Keep hit testing in the original cells while the other icons make room.
/// A missing source means the app came from a folder. A missing destination
/// leaves the original gap in place until the pointer returns.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Shift {
    pub from: Option<usize>,
    pub to: Option<usize>,
}
impl Shift {
    pub fn slot(self, i: usize) -> Option<usize> {
        if self.from == Some(i) {
            return None;
        }
        let Some(to) = self.to else { return Some(i) };
        let compact = if self.from.is_some_and(|from| i > from) { i - 1 } else { i };
        Some(compact + usize::from(compact >= to))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    /// A final visual index within the same grid.
    Reorder(usize),
    App(String),
    Into(u32),
    Out(u32),
    /// Insert before a visible root tile, or at the end. Never unpin or regroup.
    OutAt(u32, usize),
}

/// The dragged card is centered on the pointer. Touching a visible icon
/// offers grouping immediately. Only reaching its center moves the gap.
/// Hit-test the preview slots so passing an icon cannot re-arm it on exit.
pub fn app_drop(cells: &[(Pin, Rect)], from: usize, gap: usize, x: f32, y: f32) -> (Target, Rect) {
    const CENTER: f32 = 12.0;
    let shift = Shift { from: Some(from), to: Some(gap) };
    let mut best = None;
    let mut nearest = f32::INFINITY;
    for (i, (key, _)) in cells.iter().enumerate() {
        let Some(slot) = shift.slot(i) else { continue };
        let r = cells[slot].1;
        let dx = (x - r.cx()).abs();
        let dy = (y - (r.y + 32.0)).abs();
        // Half of the 52-unit drag card plus half the icon or folder cover.
        let reach = 26.0 + if matches!(key, Pin::Folder(_)) { 25.0 } else { 20.0 };
        if dx > reach || dy > reach {
            continue;
        }
        let d2 = dx * dx + dy * dy;
        if d2 < nearest {
            nearest = d2;
            best = Some((slot, key, r));
        }
    }
    let Some((slot, key, r)) = best else { return (Target::Reorder(gap), cells[gap].1) };
    let target = if nearest <= CENTER * CENTER {
        Target::Reorder(slot)
    } else {
        match key {
            Pin::App(id) => Target::App(id.clone()),
            Pin::Folder(id) => Target::Into(*id),
        }
    };
    (target, r)
}

impl Bar {
    pub fn folder(&self, id: u32) -> Option<&Folder> {
        self.start_folders.iter().find(|f| f.id == id)
    }

    pub fn containing(&self, app: &str) -> Option<&Folder> {
        self.start_folders.iter().find(|f| f.apps.iter().any(|p| p == app))
    }

    pub fn start_tiles<'a>(&'a self, fallback: &'a [String]) -> Vec<Tile<'a>> {
        self.start_pins
            .as_deref()
            .unwrap_or(fallback)
            .iter()
            .filter_map(|id| match self.containing(id) {
                Some(f) => (f.apps.first() == Some(id)).then_some(Tile::Folder(f)),
                None => Some(Tile::App(id)),
            })
            .collect()
    }

    /// Called after loading and after *every* settings change. Dropping membership
    /// never removes a pin. A lone survivor appears in the grid as a normal app.
    pub fn repair_folders(&mut self) {
        let Some(pins) = &self.start_pins else {
            self.start_folders.clear();
            return;
        };
        if self.start_folders.is_empty() {
            return;
        }
        let mut ids = HashSet::new();
        let mut used = HashSet::new();
        self.start_folders.retain_mut(|f| {
            if f.id == 0 || ids.contains(&f.id) {
                return false;
            }
            let mut local = HashSet::new();
            f.apps.retain(|p| pins.contains(p) && !used.contains(p) && local.insert(p.clone()));
            if f.apps.len() < 2 {
                return false;
            }
            ids.insert(f.id);
            used.extend(local);
            true
        });
    }

    pub fn rename_folder(&mut self, id: u32, name: &str) {
        if let Some(f) = self.start_folders.iter_mut().find(|f| f.id == id) {
            let clean: String = name.chars().filter(|c| !c.is_control()).take(64).collect();
            if !clean.trim().is_empty() {
                f.name = clean.trim().into();
            }
        }
    }

    /// Move one whole tile (including all its members), or reorder a single
    /// folder. Rebuild the flat pin list in the same order used for display.
    pub fn reorder_start(&mut self, fallback: &[String], folder: Option<u32>, item: &Pin, to: usize) -> bool {
        let mut root = self.start_tiles(fallback);
        let mut updated = None;
        if let Some(id) = folder {
            let Pin::App(app) = item else {
                return false;
            };
            let Some(f) = self.folder(id) else {
                return false;
            };
            let Some(from) = f.apps.iter().position(|key| key == app) else {
                return false;
            };
            if from == to || to >= f.apps.len() {
                return false;
            }
            let mut apps = f.apps.clone();
            crate::layout::move_item(&mut apps, from, to);
            updated = Some((id, apps));
        } else {
            let Some(from) = root.iter().position(|t| t.key() == *item) else {
                return false;
            };
            if from == to || to >= root.len() {
                return false;
            }
            crate::layout::move_item(&mut root, from, to);
        }
        let mut pins = Vec::new();
        for tile in root {
            match tile {
                Tile::App(app) => pins.push(app.to_owned()),
                Tile::Folder(f) => {
                    let apps = updated.as_ref().filter(|(id, _)| *id == f.id).map_or(&f.apps, |(_, apps)| apps);
                    pins.extend(apps.iter().cloned());
                }
            }
        }
        if pins.len() != self.start_pins.as_deref().unwrap_or(fallback).len() {
            return false;
        }
        if let Some((id, apps)) = updated {
            let Some(f) = self.start_folders.iter_mut().find(|f| f.id == id) else {
                return false;
            };
            f.apps = apps;
        }
        self.start_pins = Some(pins);
        true
    }

    /// Freeze inherited pins only on a successful drop. Keep the members together
    /// in the flat list so extracting the cover app doesn't move the folder.
    pub fn drop_start(&mut self, fallback: &[String], app: &str, target: &Target, default_name: &str) -> bool {
        let mut pins = self.start_pins.as_deref().unwrap_or(fallback).to_vec();
        if !pins.iter().any(|p| p == app) {
            return false;
        }
        let from = self.containing(app).map(|f| f.id);
        // Resolve a visual index before modifying membership. A folder occupies
        // a single cell, regardless of how many flat pins back it.
        let mut insert_before = None;
        let after = match target {
            Target::App(other) if from.is_none() && other != app && pins.contains(other) && self.containing(other).is_none() => {
                let id = (1..=u32::MAX).find(|i| self.folder(*i).is_none()).unwrap();
                self.start_folders.push(Folder { id, name: default_name.into(), apps: vec![other.clone(), app.into()] });
                other.clone()
            }
            Target::Into(id) if from.is_none() => {
                let Some(f) = self.start_folders.iter_mut().find(|f| f.id == *id) else { return false };
                let Some(last) = f.apps.last().cloned() else { return false };
                f.apps.push(app.into());
                last
            }
            Target::Out(id) | Target::OutAt(id, _) if from == Some(*id) => {
                if let Target::OutAt(_, index) = target {
                    let root = self.start_tiles(fallback);
                    if *index > root.len() {
                        return false;
                    }
                    insert_before = match root.get(*index) {
                        Some(Tile::Folder(f)) if f.id == *id => None, // place just after its own cover
                        Some(Tile::Folder(f)) => Some(f.apps.first().cloned()),
                        Some(Tile::App(id)) => Some(Some(id.to_string())),
                        None => Some(None),
                    };
                }
                let Some(f) = self.start_folders.iter_mut().find(|f| f.id == *id) else { return false };
                let Some(last) = f.apps.iter().rev().find(|p| *p != app).cloned() else { return false };
                f.apps.retain(|p| p != app);
                last
            }
            _ => return false,
        };
        pins.retain(|p| p != app);
        let at = match insert_before {
            Some(Some(next)) => pins.iter().position(|p| *p == next).unwrap_or(pins.len()),
            Some(None) => pins.len(),
            None => pins.iter().position(|p| *p == after).map_or(pins.len(), |n| n + 1),
        };
        pins.insert(at, app.into());
        self.start_pins = Some(pins);
        self.repair_folders();
        true
    }
}

pub const COLS: usize = 6;
pub const TILE: f32 = 92.0;
pub const PIN_LABEL: f32 = 30.0;

pub fn pin_height(count: usize) -> f32 {
    PIN_LABEL + count.div_ceil(COLS).max(1) as f32 * TILE
}

/// Hit testing in the scrolling body's logical coordinates, including the
/// gaps between tiles. The drawer, the search box and the footer are excluded.
pub fn pin_cell(count: usize, width: f32, x: f32, y: f32) -> Option<(usize, Rect)> {
    grid_cell(count, COLS, PIN_LABEL, width, x, y, true)
}

/// Find the slot in a scrolled grid. Only cross-grid drops add an extra cell.
pub fn grid_cell(count: usize, cols: usize, top: f32, width: f32, x: f32, y: f32, append: bool) -> Option<(usize, Rect)> {
    if count == 0 || cols == 0 || width <= 0.0 || x < 0.0 || x >= width || y < 0.0 || y >= top + count.div_ceil(cols) as f32 * TILE {
        return None;
    }
    let w = width / cols as f32;
    let row = ((y - top).max(0.0) / TILE).floor() as usize;
    let col = ((x / w).floor() as usize).min(cols - 1);
    let at = (row * cols + col).min(if append { count } else { count - 1 });
    let r = rect((at % cols) as f32 * w, top + (at / cols) as f32 * TILE, w, TILE);
    Some((at, r.inset(4.0, 3.0)))
}

/// Keep the bubble against the selected icon. On small monitors give its
/// contents a shorter scroll viewport rather than obscuring the source.
pub fn folder_bounds(from: Rect, size: (f32, f32), screen: (f32, f32)) -> Rect {
    let edge = 12.0;
    let gap = 6.0;
    let above = from.y - gap - edge;
    let below = screen.1 - edge - from.bottom() - gap;
    let up = above >= size.1 || above >= below;
    let w = size.0.min((screen.0 - edge * 2.0).max(1.0));
    let h = size.1.min(above.max(below).max(138.0)).min((screen.1 - edge * 2.0).max(1.0));
    let x = from.cx() - w / 2.0;
    let y = if up { from.y - gap - h } else { from.bottom() + gap };
    rect(x.clamp(edge, (screen.0 - w - edge).max(edge)), y.clamp(edge, (screen.1 - h - edge).max(edge)), w, h)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use Target::*;

    fn pins() -> Vec<String> {
        ["a", "b", "c", "d", "e", "f"].map(String::from).to_vec()
    }
    fn names(b: &Bar) -> Vec<&str> {
        b.start_tiles(&[])
            .into_iter()
            .map(|t| match t {
                Tile::Folder(f) => f.name.as_str(),
                Tile::App(p) => p,
            })
            .collect()
    }

    #[test]
    fn drag_contact_groups_and_only_center_moves_the_gap() {
        let cells = [
            (Pin::App("a".into()), rect(0.0, 0.0, 80.0, 86.0)),
            (Pin::App("b".into()), rect(88.0, 0.0, 80.0, 86.0)),
            (Pin::Folder(7), rect(176.0, 0.0, 80.0, 86.0)),
            (Pin::App("c".into()), rect(0.0, 92.0, 80.0, 86.0)),
        ];
        let aim = |gap, x, y| app_drop(&cells, 0, gap, x, y).0;
        assert_eq!(aim(0, 81.0, 32.0), Target::Reorder(0));
        for x in [82.0, 104.0, 115.0] {
            assert_eq!(aim(0, x, 32.0), Target::App("b".into()));
        }
        assert_eq!(aim(0, 116.0, 32.0), Target::Reorder(1));
        assert_eq!(aim(1, 150.0, 32.0), Target::Reorder(1));
        assert_eq!(aim(1, 171.0, 32.0), Target::Into(7));
        assert_eq!(aim(1, 216.0, 32.0), Target::Reorder(2));
        assert_eq!(aim(1, 72.0, 32.0), Target::App("b".into()));
        assert_eq!(aim(1, 40.0, 32.0), Target::Reorder(0));
        assert_eq!(aim(0, 40.0, 78.0), Target::App("c".into()));
        assert_eq!(aim(0, 40.0, 124.0), Target::Reorder(3));
        assert_eq!(app_drop(&cells, 1, 1, 84.0, 32.0).0, Target::App("a".into()));
    }

    #[test]
    fn inherited_pins_stay_on_the_bar_and_a_folder_takes_the_targets_slot() {
        let mut b = Bar::default();
        let original = pins();
        assert!(b.drop_start(&original, "a", &App("d".into()), "Папка"));
        assert_eq!(names(&b), ["b", "c", "Папка", "e", "f"]);
        assert_eq!(b.folder(1).unwrap().apps, ["d", "a"]);
        assert_eq!(b.pins, None);
        assert_eq!(original, pins());
        assert!(b.drop_start(&[], "b", &Into(1), ""));
        assert!(b.drop_start(&[], "e", &Into(1), ""));
        assert!(b.drop_start(&[], "f", &Into(1), ""));
        assert_eq!(b.folder(1).unwrap().apps, ["d", "a", "b", "e", "f"]);
        assert_eq!(names(&b), ["c", "Папка"]);
        assert!(b.drop_start(&[], "d", &Out(1), ""));
        assert_eq!(names(&b), ["c", "Папка", "d"]);
        assert_eq!(b.folder(1).unwrap().apps, ["a", "b", "e", "f"]);
    }

    #[test]
    fn invalid_or_stale_drops_are_noops() {
        let mut b = Bar::default();
        for to in [Into(7), Out(1), App("a".into()), App("missing".into())] {
            assert!(!b.drop_start(&pins(), "a", &to, "X"));
        }
        assert_eq!(b, Bar::default());
        b.drop_start(&pins(), "a", &App("b".into()), "X");
        let before = b.clone();
        assert!(!b.drop_start(&[], "a", &Into(1), "X"));
        assert!(!b.drop_start(&[], "a", &Out(2), "X"));
        assert!(!b.drop_start(&[], "c", &App("a".into()), "X"));
        assert!(!b.drop_start(&[], "x", &Into(1), "X"));
        assert_eq!(before, b);
    }

    #[test]
    fn extracting_the_penultimate_app_splits_without_dropping_anything() {
        let mut b = Bar::default();
        b.drop_start(&pins(), "b", &App("a".into()), "X");
        b.drop_start(&[], "e", &App("f".into()), "Y");
        assert!(b.drop_start(&[], "a", &Out(1), "X"));
        assert_eq!(names(&b), ["b", "a", "c", "d", "Y"]);
        assert!(b.folder(1).is_none());
        assert_eq!(b.folder(2).unwrap().apps, ["f", "e"]);
        let mut flat = b.start_pins.unwrap();
        flat.sort();
        assert_eq!(flat, pins());
    }

    #[test]
    fn legacy_config_rename_and_toml_round_trip() {
        let mut c = Config::parse(
            r#"[bar]
start_pins = ["Блокнот", "steam://rungameid/10", 'C:\Apps\game.exe']
"#,
        );
        assert!(c.bar.start_folders.is_empty());
        assert!(c.bar.drop_start(&[], "Блокнот", &App("steam://rungameid/10".into()), "Папка"));
        c.bar.rename_folder(1, "  Игры и софт 🖤  ");
        c.bar.rename_folder(1, "   ");
        assert_eq!(c.bar.folder(1).unwrap().name, "Игры и софт 🖤");
        let saved = toml::to_string_pretty(&c).unwrap();
        assert_eq!(Config::parse(&saved), c);
        c.bar.start_pins.as_mut().unwrap().retain(|p| p != "Блокнот");
        c.repair();
        assert_eq!(names(&c.bar), ["steam://rungameid/10", r"C:\Apps\game.exe"]);
        assert!(c.bar.start_folders.is_empty());
    }

    #[test]
    fn malformed_membership_cannot_hide_a_pin_or_duplicate_an_app() {
        let mut b = Bar { start_pins: Some(pins()), ..Default::default() };
        let folder = |id, apps: &[&str]| Folder { id, name: "X".into(), apps: apps.iter().map(|s| s.to_string()).collect() };
        b.start_folders = vec![folder(1, &["z", "a", "a"]), folder(1, &["b", "b", "a"]), folder(1, &["c", "d"]), folder(2, &["a", "f", "d"])];
        b.repair_folders();
        assert_eq!(b.folder(1).unwrap().apps, ["b", "a"]);
        assert_eq!(b.folder(2).unwrap().apps, ["f", "d"]);
        assert_eq!(names(&b), ["X", "c", "e", "X"]);
        b.start_pins = None;
        b.repair_folders();
        assert!(b.start_folders.is_empty());
    }

    #[test]
    fn drag_out_at_a_position_never_unpins_or_groups() {
        let mut c = Config::default();
        let b = &mut c.bar;
        assert!(b.drop_start(&pins(), "a", &App("c".into()), "X"));
        assert!(b.drop_start(&[], "d", &Into(1), ""));
        assert!(b.drop_start(&[], "e", &App("f".into()), "Y"));
        assert_eq!(names(b), ["b", "X", "Y"]);
        let before = b.clone();
        assert!(!b.drop_start(&[], "a", &OutAt(2, 0), ""));
        assert!(!b.drop_start(&[], "a", &OutAt(1, 4), ""));
        assert_eq!(*b, before);
        assert!(b.drop_start(&[], "c", &OutAt(1, 0), ""));
        assert_eq!(names(b), ["c", "b", "X", "Y"]);
        assert!(b.drop_start(&[], "d", &OutAt(1, 3), ""));
        assert_eq!(names(b), ["c", "b", "a", "d", "Y"]);
        assert!(b.drop_start(&[], "f", &OutAt(2, 5), ""));
        let saved = Config::parse(&toml::to_string(&c).unwrap());
        assert_eq!(names(&saved.bar), ["c", "b", "a", "d", "e", "f"]);
        assert!(saved.bar.start_folders.is_empty());
    }

    #[test]
    fn every_extraction_keeps_the_same_pins_and_other_folders() {
        let mut b = Bar::default();
        b.drop_start(&pins(), "b", &App("a".into()), "X");
        b.drop_start(&[], "c", &Into(1), "");
        b.drop_start(&[], "d", &App("f".into()), "Y");
        for app in ["a", "b", "c"] {
            for at in 0..=3 {
                let mut copied = b.clone();
                assert!(copied.drop_start(&[], app, &OutAt(1, at), ""));
                assert_eq!(copied.folder(2), b.folder(2));
                assert_eq!(names(&copied).len(), 4);
                assert!(copied.containing(app).is_none());
                let mut flat = copied.start_pins.unwrap();
                flat.sort();
                assert_eq!(flat, pins());
            }
        }
    }

    #[test]
    fn the_whole_pin_grid_accepts_drops_but_the_drawer_does_not() {
        for count in 1usize..=36 {
            for row in 0..count.div_ceil(COLS) {
                for col in 0..COLS {
                    let (i, _) = pin_cell(count, 600.0, col as f32 * 100.0, PIN_LABEL + row as f32 * TILE).unwrap();
                    assert_eq!(i, (row * COLS + col).min(count));
                }
            }
            assert!(pin_cell(count, 600.0, 10.0, pin_height(count)).is_none());
            assert!(pin_cell(count, 600.0, 10.0, -0.5).is_none());
        }
    }

    #[test]
    fn bubbles_flip_and_stay_on_screen() {
        for (w, h) in [(640.0, 480.0), (1366.0, 768.0), (1920.0, 1080.0)] {
            for x in [20.0, w / 2.0 - 44.0, w - 105.0] {
                for y in [20.0, h / 2.0 - 43.0, h - 110.0] {
                    let tile = rect(x, y, 88.0, 86.0);
                    let bubble = folder_bounds(tile, (424.0, 444.0), (w, h));
                    assert!(bubble.x >= 12.0 && bubble.y >= 12.0 && bubble.right() <= w - 12.0 && bubble.bottom() <= h - 12.0);
                    assert!(bubble.bottom() <= tile.y || bubble.y >= tile.bottom());
                    assert!(bubble.x <= tile.cx() && bubble.right() >= tile.cx());
                }
            }
        }
    }

    #[test]
    fn reorder_whole_tiles_and_change_the_cover_without_losing_pins() {
        let mut c = Config::default();
        let b = &mut c.bar;
        assert!(b.drop_start(&pins(), "b", &App("a".into()), "X"));
        assert!(b.drop_start(&[], "d", &Into(1), ""));
        assert!(b.reorder_start(&[], Some(1), &Pin::App("a".into()), 2));
        assert_eq!(b.folder(1).unwrap().apps, ["b", "d", "a"]);
        assert_eq!(names(b), ["X", "c", "e", "f"]);
        assert!(b.reorder_start(&[], None, &Pin::Folder(1), 2));
        assert_eq!(names(b), ["c", "e", "X", "f"]);
        assert!(b.reorder_start(&[], None, &Pin::App("f".into()), 1));
        assert_eq!(names(b), ["c", "f", "e", "X"]);
        assert_eq!(b.start_pins.as_deref().unwrap(), ["c", "f", "e", "b", "d", "a"]);
        assert!(b.reorder_start(&[], Some(1), &Pin::App("a".into()), 0));
        assert!(b.drop_start(&[], "a", &OutAt(1, 1), ""));
        assert_eq!(names(b), ["c", "a", "f", "e", "X"]);
        assert_eq!(b.folder(1).unwrap().apps, ["b", "d"]);
        assert_eq!(Config::parse(&toml::to_string(&c).unwrap()), c);
    }

    #[test]
    fn invalid_reorders_do_not_change_inherited_pins_or_other_folders() {
        let mut b = Bar::default();
        for dest in [0, 6, usize::MAX] {
            assert!(!b.reorder_start(&pins(), None, &Pin::App("a".into()), dest));
        }
        assert!(b.start_pins.is_none());
        assert!(b.reorder_start(&pins(), None, &Pin::App("a".into()), 5));
        assert_eq!(names(&b), ["b", "c", "d", "e", "f", "a"]);
        b.drop_start(&[], "b", &App("c".into()), "X");
        let before = b.clone();
        assert!(!b.reorder_start(&[], None, &Pin::App("b".into()), 1));
        assert!(!b.reorder_start(&[], Some(1), &Pin::App("d".into()), 0));
        assert!(!b.reorder_start(&[], Some(1), &Pin::Folder(1), 0));
        assert!(!b.reorder_start(&[], Some(42), &Pin::App("b".into()), 0));
        assert_eq!(b, before);
    }

    #[test]
    fn preview_matches_every_insert_position_including_row_boundaries() {
        for len in 1usize..=36 {
            for from in 0..len {
                for to in 0..len {
                    let motion = Shift { from: Some(from), to: Some(to) };
                    let mut order: Vec<_> = (0..len).collect();
                    crate::layout::move_item(&mut order, from, to);
                    assert_eq!(motion.slot(from), None);
                    for i in 0..len {
                        if i != from {
                            assert_eq!(order[motion.slot(i).unwrap()], i);
                        }
                    }
                }
            }
            for to in 0..=len {
                let shift = Shift { from: None, to: Some(to) };
                for i in 0..len {
                    assert_eq!(shift.slot(i), Some(if i >= to { i + 1 } else { i }));
                }
            }
        }
    }

    #[test]
    fn grid_targets_work_in_partly_filled_rows() {
        for cols in [2, 3, 4, 6] {
            for n in 2usize..=40 {
                for i in 0..n {
                    let x = (i % cols) as f32 * 100.0 + 50.0;
                    let y = (i / cols) as f32 * TILE + 46.0;
                    let (at, cell) = grid_cell(n, cols, 0.0, cols as f32 * 100.0, x, y, false).unwrap();
                    assert_eq!(at, i);
                    assert!(cell.contains(x, y));
                }
                let last = grid_cell(n, cols, 0.0, cols as f32 * 100.0, cols as f32 * 100.0 - 1.0, n.div_ceil(cols) as f32 * TILE - 1.0, false).unwrap();
                assert_eq!(last.0, n - 1);
            }
        }
    }
}
