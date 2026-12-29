//! Start and search are one panel: typing turns the first into the second.
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::start::{pin_height, Folder, Pin, Tile, COLS, PIN_LABEL, TILE};
use smooth_core::{rect, Rect};

const PAD: f32 = 18.0;
const DRAWER: f32 = 50.0;
const FOLDER_PAD: f32 = 14.0;
const FOLDER_HEADER: f32 = 38.0;
const FOLDER_GAP: f32 = 8.0;
pub const ROWS: usize = 7;
const ROW: f32 = 50.0;
/// The card next to the results: its picture, names and button, and a line for everything else that can be done.
const CARD: f32 = 198.0;
const LINE: f32 = 34.0;

/// What is pinned in Start: the user's choice, or else the taskbar's pins.
pub fn pinned(st: &State) -> Vec<String> {
    match &st.cfg.bar.start_pins {
        Some(p) => p.clone(),
        None => st.pins().to_vec(),
    }
}
fn tiles(st: &State) -> Vec<Tile<'_>> {
    st.cfg.bar.start_tiles(st.pins())
}
fn folder(st: &State) -> Option<&Folder> {
    st.start_folder.and_then(|id| st.cfg.bar.folder(id))
}
pub fn folder_cols(f: &Folder) -> usize {
    match f.apps.len() {
        0..=2 | 4 => 2,
        3 | 5..=9 => 3,
        _ => 4,
    }
}
pub fn folder_size(st: &State) -> (f32, f32) {
    let Some(f) = folder(st) else { return (240.0, 166.0) };
    let cols = folder_cols(f);
    let rows = f.apps.len().div_ceil(cols).clamp(1, 4);
    (2.0 * FOLDER_PAD + cols as f32 * 106.0, 2.0 * FOLDER_PAD + FOLDER_HEADER + FOLDER_GAP + rows as f32 * TILE)
}

pub fn folder_draw(ui: &mut Ui) {
    let Some(f) = folder(ui.st) else { return };
    let mut a = ui.p.area().inset(FOLDER_PAD, FOLDER_PAD);
    let mut head = a.cut_top(FOLDER_HEADER);
    ui.icon_button(head.cut_right(36.0).center(34.0, 34.0), g::CLOSE, tr("Close"), Act::StartFolder(None));
    head.cut_right(6.0);
    ui.field(head, Field::FolderName, tr("Folder name"), Some(g::EDIT), 14.0);
    a.cut_top(FOLDER_GAP);
    ui.out.body = Some((a, f.apps.len().div_ceil(folder_cols(f)) as f32 * TILE));
}

pub fn folder_body(ui: &mut Ui) {
    let Some(f) = folder(ui.st) else { return };
    let mut a = ui.p.area();
    let cols = folder_cols(f);
    for row in f.apps.chunks(cols) {
        for (id, r) in row.iter().zip(a.cut_top(TILE).columns(cols, 0.0)) {
            tile(ui, r, id, true);
        }
    }
}

fn extra(st: &State) -> f32 {
    if !st.start_all || !st.cfg.search.all_apps {
        return 0.0;
    }
    let apps = st.apps.len().div_ceil(COLS) as f32 * TILE;
    let files = if recent(st) > 0 { 34.0 + recent(st).div_ceil(2) as f32 * 48.0 } else { 0.0 };
    apps + files
}

pub fn pins_and_button(st: &State) -> f32 {
    pin_height(tiles(st).len()) + if st.cfg.search.all_apps { DRAWER } else { 0.0 }
}

fn searching(st: &State) -> bool {
    !st.draft(Field::Search).trim().is_empty()
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    if searching(st) {
        let list = (st.results.len().min(ROWS) as f32 * ROW).max(CARD + 3.0 * LINE);
        // Enough for any of them, so that it stays as it is while going through the list.
        let list = st.results.iter().take(ROWS).map(|h| CARD + h.more.len() as f32 * LINE).fold(list, f32::max);
        return (800.0f32.min(ctx.w - 24.0), PAD + 48.0 + 12.0 + list + 12.0 + 20.0 + PAD);
    }
    let list = pins_and_button(st) + extra(st).min(2.4 * TILE);
    (640.0f32.min(ctx.w - 24.0), (PAD + 48.0 + 12.0 + list + 10.0 + 40.0 + PAD).min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let top = a.cut_top(48.0);
    ui.field(top, Field::Search, tr("Search apps, files and the web"), Some(g::SEARCH), 15.0);
    a.cut_top(12.0);
    if searching(st) {
        return results(ui, a);
    }
    let mut foot = a.cut_bottom(40.0);
    a.cut_bottom(10.0);
    // Keep the collapsed button within reach even if the pins span several screens.
    if st.cfg.search.all_apps && !st.start_all {
        drawer(ui, a.cut_bottom(DRAWER));
        ui.out.body = Some((a, pin_height(tiles(st).len())));
    } else {
        ui.out.body = Some((a, pins_and_button(st) + extra(st)));
    }

    let me = foot.cut_left(260.0);
    let pic = rect(me.x, me.cy() - 15.0, 30.0, 30.0);
    ui.p.fill(pic, 15.0, c.accent);
    let name = if st.user.is_empty() { &st.cfg.general.name } else { &st.user };
    let initial: String = name.chars().next().unwrap_or('S').to_uppercase().collect();
    ui.center(&initial, pic, 13.5, 600, c.on_accent);
    ui.text(name, rect(pic.right() + 10.0, me.y, me.w - 40.0, me.h), 13.0, 600, c.text);
    ui.spot(me.inset(-4.0, 1.0), tr("Account settings"), 16.0, Act::Url("ms-settings:yourinfo".into()));
    for (gl, l, act) in [
        // Behind a menu, so that no single click turns the computer off.
        (g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power))),
        (g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
        (g::SETTINGS, tr("Windows settings"), Act::Url("ms-settings:".into())),
    ] {
        let b = foot.cut_right(40.0);
        ui.icon_button(b.center(36.0, 36.0), gl, l, act).tip = Some(l.into());
    }
}
fn recent(st: &State) -> usize {
    if st.cfg.search.recent {
        st.recent.len().min(6)
    } else {
        0
    }
}

pub fn app_picture(ui: &Ui, id: &str, r: Rect) {
    let key = ui.st.cfg.bar.icons.get(id).map_or(id, |s| s.as_str());
    ui.picture(&IconRef::App(key.into()), r);
}

fn tile(ui: &mut Ui, r: Rect, id: &str, pinned: bool) {
    let name = ui.st.app_name(id);
    let q = r.inset(4.0, 3.0);
    let spot = ui.spot(q, &name, 16.0, Act::Launch(id.into()));
    spot.alt = Act::Open(What::Menu(Menu::StartApp(id.into())));
    if pinned {
        spot.drag = Some(id.into());
    }
    if !pinned || !ui.separate_pins {
        app_tile_pixels(ui, q, id, &name);
    }
}

fn app_tile_pixels(ui: &Ui, q: Rect, id: &str, name: &str) {
    app_picture(ui, id, rect(q.cx() - 20.0, q.y + 12.0, 40.0, 40.0));
    ui.center(name, rect(q.x + 5.0, q.bottom() - 28.0, q.w - 10.0, 20.0), 12.0, 400, ui.c.text);
}

fn folder_tile(ui: &mut Ui, r: Rect, f: &Folder) {
    let q = r.inset(4.0, 3.0);
    let title = if f.name.is_empty() { tr("Folder") } else { &f.name };
    let open = ui.st.start_folder == Some(f.id) && !ui.st.start_drag_out;
    let spot = ui.spot(q, title, 16.0, Act::StartFolder(Some(f.id)));
    spot.alt = Act::RenameFolder(f.id);
    spot.detail = format!("{} · {}", tr("Folder"), f.apps.len());
    if !open {
        spot.tip = Some(format!("{} · {}", title, f.apps.len()));
    }
    if !ui.separate_pins {
        folder_pixels(ui, q, f, open);
    }
}

pub fn pin_pixels(ui: &Ui, item: &Pin, q: Rect) {
    match item {
        Pin::App(id) => app_tile_pixels(ui, q, id, &ui.st.app_name(id)),
        Pin::Folder(k) => {
            if let Some(f) = ui.st.cfg.bar.folder(*k) {
                folder_pixels(ui, q, f, ui.st.start_folder == Some(*k) && !ui.st.start_drag_out);
            }
        }
    }
}

fn folder_pixels(ui: &Ui, q: Rect, f: &Folder, open: bool) {
    let title = if f.name.is_empty() { tr("Folder") } else { &f.name };
    let cover = rect(q.cx() - 25.0, q.y + 7.0, 50.0, 50.0);
    folder_cover(ui, cover, f, open);
    ui.center(title, rect(q.x + 5.0, q.bottom() - 28.0, q.w - 10.0, 20.0), 12.0, 500, ui.c.text);
}

pub fn folder_cover(ui: &Ui, cover: Rect, f: &Folder, open: bool) {
    ui.p.fill(cover, 14.0, ui.c.track);
    ui.p.stroke(cover.inset(0.75, 0.75), 13.5, if open { 1.5 } else { 1.0 }, if open { ui.c.accent } else { ui.c.text.alpha(0.14) });
    for (i, app) in f.apps.iter().take(4).enumerate() {
        let x = cover.x + 5.0 + (i % 2) as f32 * 22.0;
        let y = cover.y + 5.0 + (i / 2) as f32 * 22.0;
        app_picture(ui, app, rect(x, y, 18.0, 18.0));
    }
}

fn drawer(ui: &mut Ui, r: Rect) {
    let arrow = if ui.st.start_all { g::UP } else { g::DOWN };
    ui.button(r.inset(4.0, 5.0), Some(arrow), tr("All apps"), Kind::Normal, Act::ToggleStartApps);
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    ui.text(tr("Pinned"), a.cut_top(PIN_LABEL).inset(6.0, 0.0), 13.0, 600, c.dim);
    let pins = tiles(st);
    if pins.is_empty() {
        ui.text(tr("Right-click an app to pin it here"), a.cut_top(TILE).inset(6.0, 0.0), 13.0, 400, c.faint);
    }
    for row in pins.chunks(COLS) {
        for (item, r) in row.iter().zip(a.cut_top(TILE).columns(COLS, 0.0)) {
            match item {
                Tile::App(id) => tile(ui, r, id, true),
                Tile::Folder(f) => folder_tile(ui, r, f),
            }
        }
    }
    if !st.cfg.search.all_apps || !st.start_all {
        return;
    }
    drawer(ui, a.cut_top(DRAWER));
    for row in st.apps.chunks(COLS) {
        for (app, r) in row.iter().zip(a.cut_top(TILE).columns(COLS, 0.0)) {
            tile(ui, r, &app.id, false);
        }
    }
    if recent(st) > 0 {
        ui.text(tr("Recent"), a.cut_top(34.0).inset(6.0, 0.0), 13.0, 600, c.dim);
        for row in st.recent[..recent(st)].chunks(2) {
            for ((name, path), mut r) in row.iter().zip(a.cut_top(48.0).columns(2, 6.0)) {
                r = r.inset(2.0, 2.0);
                ui.spot(r, name, 12.0, Act::Url(path.clone())).alt = Act::Open(What::Menu(Menu::File(path.clone())));
                r.cut_left(8.0);
                ui.picture(&IconRef::File(path.clone()), r.cut_left(28.0).center(26.0, 26.0));
                r.cut_left(10.0);
                ui.text(name, r, 12.5, 400, c.text);
            }
        }
    }
}

fn results(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut foot = a.cut_bottom(20.0);
    for (key, what) in [("Enter", tr("Open")), ("Ctrl + Enter", tr("As administrator")), ("↑ ↓", tr("Choose")), ("Esc", tr("Close"))] {
        let w = ui.p.measure(key, 11.0, 600) + 12.0;
        let k = foot.cut_left(w);
        ui.p.fill(k, 6.0, c.track);
        ui.center(key, k, 11.0, 600, c.dim);
        foot.cut_left(7.0);
        let w = ui.p.measure(what, 11.5, 400) + 18.0;
        ui.text(what, foot.cut_left(w), 11.5, 400, c.faint);
    }
    a.cut_bottom(12.0);
    let mut side = a.cut_right(a.w * 0.4);
    a.cut_right(14.0);
    if st.results.is_empty() {
        ui.empty(a, g::SEARCH, tr("Nothing found"), st.draft(Field::Search));
        return;
    }
    for (i, h) in st.results.iter().take(ROWS).enumerate() {
        let r = a.cut_top(ROW);
        let q = r.inset(0.0, 1.5);
        if i == st.selected {
            ui.out.ring = Some((q, 13.0));
        }
        let s = ui.spot(q, &format!("{}. {}", h.title, h.kind), 13.0, Act::Result(i));
        s.role = Role::Radio(i == st.selected);
        s.alt = match (&h.act, &h.icon) {
            (Act::Launch(id), _) => Act::Open(What::Menu(Menu::StartApp(id.clone()))),
            (_, IconRef::File(p)) => Act::Open(What::Menu(Menu::File(p.clone()))),
            _ => Act::None,
        };
        let mut r = q.inset(10.0, 0.0);
        ui.picture(&h.icon, r.cut_left(30.0).center(28.0, 28.0));
        r.cut_left(12.0);
        let w = ui.p.measure(h.kind, 11.5, 400) + 4.0;
        ui.right(h.kind, r.cut_right(w), 11.5, 400, c.faint);
        r.cut_right(8.0);
        if h.sub.is_empty() {
            ui.text(&h.title, r, 13.5, 600, c.text);
        } else {
            ui.text(&h.title, rect(r.x, r.y + 5.0, r.w, 20.0), 13.5, 600, c.text);
            ui.text(&h.sub, rect(r.x, r.y + 24.0, r.w, 17.0), 11.5, 400, c.dim);
        }
    }
    let Some(h) = st.results.get(st.selected) else { return };
    ui.card(side);
    side = side.inset(14.0, 16.0);
    let file = matches!(h.icon, IconRef::File(_));
    let pic = side.cut_top(if file { 76.0 } else { 62.0 });
    match &h.icon {
        IconRef::File(p) => ui.picture(&IconRef::File(format!("preview:{p}")), pic.center(110.0, 72.0)),
        i => ui.picture(i, pic.center(58.0, 58.0)),
    }
    side.cut_top(10.0);
    ui.center(&h.title, side.cut_top(24.0), 16.0, 600, c.text);
    ui.center(if h.sub.is_empty() { h.kind } else { &h.sub }, side.cut_top(20.0), 12.0, 400, c.dim);
    side.cut_top(12.0);
    ui.button(side.cut_top(36.0), None, tr("Open"), Kind::Primary, Act::Result(st.selected));
    for (gl, l, act) in &h.more {
        if side.h < LINE {
            break;
        }
        side.cut_top(2.0);
        let mut r = side.cut_top(32.0);
        let bad = *gl == g::DELETE;
        ui.spot(r, l, 10.0, act.clone());
        r.cut_left(10.0);
        ui.p.icon(*gl, r.cut_left(18.0), 14.0, if bad { c.bad } else { c.dim });
        r.cut_left(10.0);
        ui.text(l, r, 13.0, 400, if bad { c.bad } else { c.text });
    }
}
