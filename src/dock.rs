//! The main window as `egui_tiles`: playback, library, routing and analysis are tabs that can
//! be split, moved, closed, folded and floated in OS windows of their own; ☰ opens the closed
//! ones again beside the library. The layout is kept in `layout-auto.toml`.
use crate::main_menu::Menu;
use eframe::egui;
use egui_tiles::{Container, Linear, LinearDir, Tile, TileId, Tiles, Tree};
use float::Host;
use std::collections::{HashMap, HashSet};

mod app_panes;
mod collapse;
mod file;
mod finder;
mod float;
mod geometry;
mod history;
mod owner;
mod panes;
mod persist;
mod picker;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Pane {
    Playback,
    Library,
    Routing,
    Analysis,
}

impl Pane {
    pub(crate) const ALL: [Self; 4] =
        [Self::Playback, Self::Library, Self::Routing, Self::Analysis];

    pub(crate) fn title(self) -> &'static str {
        crate::i18n::t(match self {
            Self::Playback => "pane_playback",
            Self::Library => "pane_library",
            Self::Routing => "pane_routing",
            Self::Analysis => "pane_analysis",
        })
    }

    /// The key of its item in ☰; the library holds ☰, so it is never closed.
    fn key(self) -> Option<(egui::Key, &'static str)> {
        match self {
            Self::Playback => Some((egui::Key::P, "P")),
            Self::Library => None,
            Self::Routing => Some((egui::Key::T, "T")),
            Self::Analysis => Some((egui::Key::A, "A")),
        }
    }

    /// Whether its contents read keys of the whole window, so it is drawn unseen while hidden.
    fn has_keys(self) -> bool {
        self != Self::Analysis
    }

    /// Opened beside the library: playback above it, the others to its right.
    fn side(self) -> LinearDir {
        match self {
            Self::Playback => LinearDir::Vertical,
            Self::Library | Self::Routing | Self::Analysis => LinearDir::Horizontal,
        }
    }

    /// What a new tab group of the pane takes along its side, in points.
    fn room(self) -> f32 {
        match self {
            Self::Playback => PLAYBACK,
            Self::Library => LIBRARY,
            Self::Routing | Self::Analysis => SIDEBAR,
        }
    }

    /// The pane holding the menu's button.
    fn of_menu(menu: Menu) -> Self {
        match menu {
            Menu::Settings => Self::Library,
            Menu::Analysis => Self::Analysis,
        }
    }
}

/// The height of each tab bar.
const TAB_BAR: f32 = 24.0;
/// Between two tabs side by side.
const GAP: f32 = 1.0;

/// The first layout's sizes, in points of a 1200 x 800 window.
const PLAYBACK: f32 = 220.0;
const LIBRARY: f32 = 880.0;
const SIDEBAR: f32 = 320.0;
const ROUTING: f32 = 300.0;
const ANALYSIS: f32 = 420.0;
const BODY: f32 = 580.0;

/// What draws the panes: the app, or a stand-in in tests.
pub(crate) trait Contents {
    fn dock(&mut self) -> &mut Dock;
    fn pane(&mut self, ui: &mut egui::Ui, pane: Pane);
    /// Reads the menus' keys of an OS window of panes; the main window reads them before `show`.
    fn menu_keys(&mut self, ctx: &egui::Context);
    /// Whether F6 and its kin move and fold the groups: off while a dialog takes the keys.
    fn dock_keys(&mut self, ctx: &egui::Context) -> bool;
}

/// Where every pane is: in the main window's tree, or in the tree of an OS window of its own.
pub(crate) struct Dock {
    tree: Tree<Pane>,
    floating: Vec<float::Float>,
    /// The panes in no tab, as of the frame being drawn; ☰ lists them.
    closed: Vec<Pane>,
    /// Asked from ☰ while a tree is out to be drawn.
    asked: Vec<Pane>,
    /// The panes of the tree out to be drawn.
    lent: Vec<Pane>,
    /// The main tree's pane tile asked to float; it does once every window of the frame is drawn.
    floated: Option<TileId>,
    /// A menu opened by its key in a window without its button, to open where the button is.
    menu: Option<(egui::ViewportId, Menu)>,
    /// The main window's group last focused by F6 or a click.
    focus: Option<TileId>,
    /// The folded groups, each by its panes sorted.
    folded: HashSet<Vec<Pane>>,
    /// The finder of Ctrl+Shift+F6, over the groups of a window.
    finder: Option<(Host, finder::Finder)>,
    /// Where an OS window is asked to be: outer position, inner size.
    placed: HashMap<egui::ViewportId, egui::Rect>,
    /// Where an OS window was last drawn, in the same terms.
    seen: HashMap<egui::ViewportId, egui::Rect>,
    /// `layout-auto.toml`, once the app keeps the layout in it.
    file: Option<persist::LayoutFile>,
    /// The list a layout is chosen from, while it is open.
    picker: picker::Picker,
    /// The list of layouts asked from ☰ while a tree is out to be drawn; it opens on the next
    /// frame, on the whole layout.
    pick_asked: Option<LayoutList>,
}

fn simplification() -> egui_tiles::SimplificationOptions {
    egui_tiles::SimplificationOptions {
        all_panes_must_have_tabs: true,
        ..Default::default()
    }
}

fn linear(tiles: &mut Tiles<Pane>, dir: LinearDir, children: [(TileId, f32); 2]) -> TileId {
    let mut l = Linear::new(dir, children.map(|(t, _)| t).to_vec());
    for (tile, share) in children {
        l.shares.set_share(tile, share);
    }
    tiles.insert_container(Container::Linear(l))
}

impl Default for Dock {
    /// Playback above; the library left of routing, with analysis below routing.
    fn default() -> Self {
        let mut tiles = Tiles::default();
        let [playback, library, routing, analysis] = Pane::ALL.map(|pane| {
            let child = tiles.insert_pane(pane);
            tiles.insert_tab_tile(vec![child])
        });
        let side = linear(
            &mut tiles,
            LinearDir::Vertical,
            [(routing, ROUTING), (analysis, ANALYSIS)],
        );
        let body = linear(
            &mut tiles,
            LinearDir::Horizontal,
            [(library, LIBRARY), (side, SIDEBAR)],
        );
        let root = linear(
            &mut tiles,
            LinearDir::Vertical,
            [(playback, PLAYBACK), (body, BODY)],
        );
        Self {
            tree: Tree::new(egui::Id::unique("main_dock"), root, tiles),
            floating: vec![],
            closed: vec![],
            asked: vec![],
            lent: vec![],
            floated: None,
            menu: None,
            focus: None,
            folded: HashSet::new(),
            finder: None,
            placed: HashMap::new(),
            seen: HashMap::new(),
            file: None,
            picker: Default::default(),
            pick_asked: None,
        }
    }
}

impl Dock {
    /// Whether `pane` is in some window.
    pub(crate) fn has(&self, pane: Pane) -> bool {
        self.lent.contains(&pane) || self.host_of(pane).is_some()
    }

    pub(crate) fn closed(&self) -> &[Pane] {
        &self.closed
    }

    /// Opens `pane` once the tree is drawn.
    pub(crate) fn ask(&mut self, pane: Pane) {
        self.asked.push(pane);
    }

    /// The tabs holding `pane`.
    fn group(&self, pane: Pane) -> Option<TileId> {
        let tiles = &self.tree.tiles;
        tiles.parent_of(tiles.find_pane(&pane)?)
    }

    /// Brings `pane` to the front of its tabs in the window it is in, unfolded, or puts it in
    /// new tabs beside the library.
    pub(crate) fn open(&mut self, pane: Pane) {
        if self.lent.contains(&pane) {
            self.asked.push(pane);
            return;
        }
        self.unfold(pane);
        let Some(host) = self.host_of(pane) else {
            self.split(pane);
            return;
        };
        let tiles = &mut self.tree_mut(host).tiles;
        let Some(tile) = tiles.find_pane(&pane) else {
            return;
        };
        let group = tiles.parent_of(tile);
        if let Some(Tile::Container(Container::Tabs(tabs))) = group.and_then(|g| tiles.get_mut(g)) {
            tabs.set_active(tile);
        }
    }

    /// The window keeps its size; the tabs there give up what the new ones take.
    fn split(&mut self, pane: Pane) {
        // The library may be in a window of its own.
        let anchor = self.group(Pane::Library).or(self.tree.root);
        let tiles = &mut self.tree.tiles;
        let child = tiles.insert_pane(pane);
        let group = tiles.insert_tab_tile(vec![child]);
        let Some(anchor) = anchor else {
            self.tree.root = Some(group);
            return;
        };
        let dir = pane.side();
        let along = |r: egui::Rect| match dir {
            LinearDir::Horizontal => r.width(),
            LinearDir::Vertical => r.height(),
        };
        // Shares in points, so the tabs there keep their proportions.
        let extent = |tiles: &Tiles<Pane>, t: TileId| tiles.rect(t).map_or(1.0, along);
        let before = pane == Pane::Playback;
        let parent = tiles.parent_of(anchor);
        match parent.and_then(|p| tiles.get(p)) {
            Some(Tile::Container(Container::Linear(l))) if l.dir == dir => {
                let mut l = l.clone();
                for &c in &l.children.clone() {
                    l.shares.set_share(c, extent(tiles, c));
                }
                let at = l.children.iter().position(|&c| c == anchor).unwrap_or(0);
                l.children.insert(if before { at } else { at + 1 }, group);
                l.shares.set_share(group, pane.room());
                *tiles.get_mut(parent.unwrap()).unwrap() = Tile::Container(Container::Linear(l));
            }
            _ => {
                let anchored = (anchor, extent(tiles, anchor));
                let added = (group, pane.room());
                let pair = if before {
                    [added, anchored]
                } else {
                    [anchored, added]
                };
                let split = linear(tiles, dir, pair);
                match parent.and_then(|p| tiles.get_mut(p)) {
                    Some(Tile::Container(c)) => {
                        let _ = c.replace_child(anchor, split);
                    }
                    _ => self.tree.root = Some(split),
                }
            }
        }
    }
}

/// The panes under `tile`, in tree order.
fn collect_panes(tiles: &Tiles<Pane>, tile: TileId, panes: &mut Vec<Pane>) {
    match tiles.get(tile) {
        Some(Tile::Pane(pane)) => panes.push(*pane),
        Some(Tile::Container(c)) => c.children().for_each(|&t| collect_panes(tiles, t, panes)),
        None => {}
    }
}

/// ☰'s items for the closed panes; returns the one clicked or keyed.
pub(crate) fn reopen_items(ui: &mut egui::Ui, closed: &[Pane]) -> Option<Pane> {
    let mut asked = None;
    for (i, &pane) in closed.iter().enumerate() {
        let Some((key, letter)) = pane.key() else {
            continue;
        };
        if i == 0 {
            ui.separator();
        }
        let label = crate::i18n::render("dock_show", &[("pane", pane.title()), ("key", letter)]);
        if Menu::Settings.take(ui.ctx(), key) || ui.button(label).clicked() {
            asked = Some(pane);
            egui::Popup::close_all(ui.ctx());
        }
    }
    asked
}

/// A list a layout is chosen from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LayoutList {
    Presets,
    History,
}

/// ☰'s items opening the lists of layouts, shown while a list can open; returns the list
/// clicked or keyed.
pub(crate) fn layout_items(ui: &mut egui::Ui, can_pick: bool) -> Option<LayoutList> {
    if !can_pick {
        return None;
    }
    ui.separator();
    let mut asked = None;
    for (list, key, label) in [
        (LayoutList::Presets, egui::Key::L, "dock_layout_presets"),
        (LayoutList::History, egui::Key::H, "dock_layout_history"),
    ] {
        if Menu::Settings.take(ui.ctx(), key) || ui.button(crate::i18n::t(label)).clicked() {
            egui::Popup::close_all(ui.ctx());
            asked = Some(list);
        }
    }
    asked
}

/// Draws the main tree in the rest of the window and every OS window of panes, then the keys of
/// the panes not drawn in the main window.
pub(crate) fn show(ui: &mut egui::Ui, c: &mut impl Contents) {
    let ctx = ui.ctx().clone();
    // Every OS window draws with this context's fonts.
    crate::i18n::add_font(&ctx);
    let dock = c.dock();
    match dock.pick_asked.take() {
        Some(LayoutList::History) => dock.pick_layout(),
        Some(LayoutList::Presets) => dock.pick_presets(),
        None => {}
    }
    picker::show(&ctx, c.dock());
    float::route_menu(&ctx, c.dock(), Host::Main);
    let dock = c.dock();
    for pane in std::mem::take(&mut dock.asked) {
        dock.open(pane);
    }
    collapse::keys(&ctx, c, Host::Main);
    let dock = c.dock();
    dock.closed = Pane::ALL.into_iter().filter(|&p| !dock.has(p)).collect();
    let mut drawn = egui::CentralPanel::default()
        .frame(egui::Frame::NONE)
        .show(ui, |ui| panes::draw(ui, c, Host::Main))
        .inner;
    // An embedded window reads the main window's keys.
    drawn.extend(float::windows(&ctx, c));
    let dock = c.dock();
    if let Some(tile) = dock.floated.take() {
        dock.float(tile);
    }
    dock.prune_finder();
    for pane in Pane::ALL
        .into_iter()
        .filter(|p| p.has_keys() && !drawn.contains(p))
    {
        panes::unseen(ui, c, pane);
    }
    persist::follow(&ctx, c.dock());
}
