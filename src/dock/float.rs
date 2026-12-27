//! Panes outside the main window, in the trees of OS windows of their own; each window is an
//! immediate viewport (an OS window under eframe, an embedded `egui::Window` headless).
use super::{Contents, Dock, Menu, Pane, collapse, collect_panes, panes, simplification};
use crate::i18n::t;
use eframe::egui;
use egui_tiles::{TileId, Tiles, Tree};

/// The row of the dock button above a window's tree.
const DOCK_ROW: f32 = 28.0;
/// A window whose pane had no size yet.
const SIZE: egui::Vec2 = egui::vec2(480.0, 360.0);

/// A window the panes are drawn in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Host {
    Main,
    Float(egui::ViewportId),
}

impl Host {
    fn viewport(self) -> egui::ViewportId {
        match self {
            Self::Main => egui::ViewportId::ROOT,
            Self::Float(id) => id,
        }
    }
}

/// An OS window outside the main window, with a tree of its own.
pub(super) struct Float {
    pub(super) id: egui::ViewportId,
    pub(super) tree: Tree<Pane>,
    /// Inner size the window opens with, unless it is placed.
    size: egui::Vec2,
    /// Not yet brought to the front.
    fresh: bool,
    /// The main window owns the native window.
    owned: bool,
    /// The group last focused by F6 or a click.
    pub(super) focus: Option<TileId>,
}

impl Float {
    /// A window of `pane` alone.
    fn single(pane: Pane, size: egui::Vec2) -> Self {
        let mut tiles = Tiles::default();
        let child = tiles.insert_pane(pane);
        let root = tiles.insert_tab_tile(vec![child]);
        Self {
            size,
            ..Self::new(pane, root, tiles)
        }
    }

    /// A window of the tree `root` in `tiles`, by an id of its `first` pane, so the same pane
    /// gets the same window.
    pub(super) fn new(first: Pane, root: TileId, tiles: Tiles<Pane>) -> Self {
        let id = egui::ViewportId::from_hash_of(("cat-plugin-player-dock", first));
        Self {
            id,
            // Not the main tree's id: its tiles of the same number would share widget ids.
            tree: Tree::new(id.0.with("dock"), root, tiles),
            size: SIZE,
            fresh: true,
            owned: false,
            focus: None,
        }
    }

    pub(super) fn panes(&self) -> Vec<Pane> {
        panes_of(&self.tree)
    }

    /// The window's title: its panes' names.
    fn title(&self) -> String {
        let names: Vec<_> = self.panes().into_iter().map(Pane::title).collect();
        names.join(" / ")
    }
}

/// The panes of `tree`, in tree order.
fn panes_of(tree: &Tree<Pane>) -> Vec<Pane> {
    let mut panes = vec![];
    if let Some(root) = tree.root {
        collect_panes(&tree.tiles, root, &mut panes);
    }
    panes
}

impl Dock {
    /// The window holding `pane`; none while it is closed or out to be drawn.
    pub(super) fn host_of(&self, pane: Pane) -> Option<Host> {
        let floats = self.floating.iter().map(|f| (Host::Float(f.id), &f.tree));
        ([(Host::Main, &self.tree)].into_iter().chain(floats))
            .find(|(_, tree)| tree.tiles.find_pane(&pane).is_some())
            .map(|(host, _)| host)
    }

    pub(super) fn tree_of(&self, host: Host) -> Option<&Tree<Pane>> {
        match host {
            Host::Main => Some(&self.tree),
            Host::Float(id) => self.floating.iter().find(|f| f.id == id).map(|f| &f.tree),
        }
    }

    /// The tree of `host`; the main one for a window gone.
    pub(super) fn tree_mut(&mut self, host: Host) -> &mut Tree<Pane> {
        match host {
            Host::Float(id) => match self.floating.iter().position(|f| f.id == id) {
                Some(at) => &mut self.floating[at].tree,
                None => &mut self.tree,
            },
            Host::Main => &mut self.tree,
        }
    }

    /// The panes of every OS window, window by window.
    #[cfg(test)]
    pub(super) fn floating_panes(&self) -> Vec<Pane> {
        self.floating.iter().flat_map(Float::panes).collect()
    }

    /// Takes the tree of `host` out to be drawn; what is opened meanwhile waits for `give_back`.
    pub(super) fn lend(&mut self, host: Host) -> Option<Tree<Pane>> {
        if let Host::Float(id) = host {
            self.floating.iter().find(|f| f.id == id)?;
        }
        let tree = self.tree_mut(host);
        let tree = std::mem::replace(tree, Tree::empty(tree.id()));
        self.lent = panes_of(&tree);
        Some(tree)
    }

    pub(super) fn give_back(&mut self, host: Host, tree: Tree<Pane>) {
        *self.tree_mut(host) = tree;
        self.lent.clear();
        self.floating.retain(|f| !f.tree.is_empty());
        for pane in std::mem::take(&mut self.asked) {
            self.open(pane);
        }
    }

    /// Moves the pane of the main tree's `tile` into a window of its own, as large as its tabs
    /// were.
    pub(super) fn float(&mut self, tile: TileId) {
        let tiles = &self.tree.tiles;
        let Some(&pane) = tiles.get_pane(&tile) else {
            return;
        };
        let size = (tiles.parent_of(tile).and_then(|g| tiles.rect(g)))
            .map_or(SIZE, |r| r.size() + egui::vec2(0.0, DOCK_ROW));
        self.tree.remove_recursively(tile);
        self.tree.simplify(&simplification());
        self.floating.push(Float::single(pane, size));
    }

    /// Readies a layout shown in place of another, whose OS windows close: its windows open
    /// where they were last drawn, owned again, and leave the focus where it is.
    pub(super) fn reopened(&mut self) {
        let seen = std::mem::take(&mut self.seen);
        self.placed.extend(seen);
        for float in &mut self.floating {
            float.fresh = false;
            float.owned = false;
        }
    }

    /// Puts every pane of window `id` back in the main tree, beside the library as ☰ opens them.
    fn dock_window(&mut self, id: egui::ViewportId) {
        let Some(at) = self.floating.iter().position(|f| f.id == id) else {
            return;
        };
        if self.menu.is_some_and(|(menu, _)| menu == id) {
            self.menu = None;
        }
        // The pane floated again opens where its window was.
        if let Some(rect) = self.seen.remove(&id) {
            self.placed.insert(id, rect);
        }
        for pane in self.floating.remove(at).panes() {
            self.split(pane);
        }
    }
}

/// The tab's menu.
pub(super) fn menu(response: &egui::Response, float: &mut bool) {
    response.context_menu(|ui| {
        if ui.button(t("dock_float")).clicked() {
            *float = true;
        }
    });
}

/// A menu opened by its key opens its pane; in an OS window without the menu's button, the
/// menu moves to the window holding it, which comes to the front.
pub(super) fn route_menu(ctx: &egui::Context, dock: &mut Dock, here: Host) {
    if let Some(menu) = Menu::current(ctx) {
        let pane = Pane::of_menu(menu);
        dock.open(pane);
        let there = dock.host_of(pane).unwrap_or(Host::Main);
        // An embedded window draws in the main window's viewport.
        if there != here && !ctx.embed_viewports() {
            egui::Popup::close_all(ctx);
            dock.menu = Some((there.viewport(), menu));
            ctx.send_viewport_cmd_to(there.viewport(), egui::ViewportCommand::Focus);
            ctx.request_repaint_of(there.viewport());
        }
    }
    if let Some((_, menu)) = dock.menu.filter(|(id, _)| *id == here.viewport()) {
        dock.menu = None;
        menu.open(ctx);
    }
}

/// Draws every OS window; one docked by its button or closed puts its panes back in the main
/// tree. Returns the panes drawn in embedded windows, which read the main window's keys.
pub(super) fn windows(ctx: &egui::Context, c: &mut impl Contents) -> Vec<Pane> {
    let mut embedded = vec![];
    let ids: Vec<_> = c.dock().floating.iter().map(|f| f.id).collect();
    for id in ids {
        let Some(float) = c.dock().floating.iter_mut().find(|f| f.id == id) else {
            continue;
        };
        let title = float.title();
        let size = float.size;
        let fresh = std::mem::take(&mut float.fresh);
        let placed = c.dock().placed.get(&id).copied();
        let mut builder = egui::ViewportBuilder::default()
            .with_title(title.clone())
            .with_inner_size(placed.map_or(size, |r| r.size()));
        if let Some(rect) = placed {
            builder = builder.with_position(rect.min);
        }
        if fresh {
            ctx.send_viewport_cmd_to(id, egui::ViewportCommand::Focus);
        }
        let host = Host::Float(id);
        let mut docked = false;
        let (native, drawn) = ctx.show_viewport_immediate(id, builder, |ui, class| {
            let native = class != egui::ViewportClass::EmbeddedWindow;
            let ctx = ui.ctx().clone();
            if native {
                c.menu_keys(&ctx);
                route_menu(&ctx, c.dock(), host);
                collapse::keys(&ctx, c, host);
                let viewport = ctx.input(|i| i.viewport().clone());
                docked = viewport.close_requested();
                if let (Some(outer), Some(inner)) = (viewport.outer_rect, viewport.inner_rect) {
                    let rect = egui::Rect::from_min_size(outer.min, inner.size());
                    c.dock().seen.insert(id, rect);
                }
            }
            let mut contents = |ui: &mut egui::Ui| {
                let row = egui::vec2(ui.available_width(), DOCK_ROW);
                let layout = egui::Layout::left_to_right(egui::Align::Center);
                ui.allocate_ui_with_layout(row, layout, |ui| {
                    docked |= ui.button(t("dock_dock")).clicked();
                });
                panes::draw(ui, c, host)
            };
            let drawn = if native {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ui, contents)
                    .inner
            } else {
                contents(ui)
            };
            (native, drawn)
        });
        if !native {
            embedded.extend(drawn);
        }
        let dock = c.dock();
        if docked {
            dock.dock_window(id);
            continue;
        }
        if let Some(float) = dock.floating.iter_mut().find(|f| f.id == id)
            && native
            && !float.owned
        {
            let main = ctx
                .input(|i| i.viewport().title.clone())
                .unwrap_or_default();
            float.owned = super::owner::adopt(&main, &title);
        }
    }
    embedded
}
