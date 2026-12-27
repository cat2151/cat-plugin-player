//! One frame of a tree: the panes drawn through `egui_tiles`, and what was clicked on them.
use super::{Contents, GAP, Host, Pane, TAB_BAR, collapse, float, simplification};
use eframe::egui;
use egui_tiles::{Tile, TileId, Tiles, UiResponse};

/// Borrows the contents for one frame of `Tree::ui`.
pub(super) struct Panes<'a, C> {
    pub(super) c: &'a mut C,
    /// The window of the tree.
    host: Host,
    /// The panes drawn on this frame; the others are elsewhere, behind another tab or folded.
    drawn: Vec<Pane>,
    /// The pane tile pressed on this frame, its tab or its contents.
    touched: Option<TileId>,
    /// The pane tile whose tab menu asked for a window of its own.
    float: Option<TileId>,
    pub(super) collapse: collapse::Frame,
}

impl<C: Contents> egui_tiles::Behavior<Pane> for Panes<'_, C> {
    fn pane_ui(&mut self, ui: &mut egui::Ui, tile: TileId, pane: &mut Pane) -> UiResponse {
        if self.strip(ui, tile, *pane) {
            return UiResponse::None;
        }
        if ui.input(|i| i.pointer.any_pressed()) && ui.rect_contains_pointer(ui.max_rect()) {
            self.touched = Some(tile);
        }
        self.drawn.push(*pane);
        egui::Frame::central_panel(ui.style()).show(ui, |ui| {
            ui.set_min_size(ui.available_size());
            if *pane == Pane::Library {
                let dock = self.c.dock();
                for error in [dock.layout_error(), dock.history_error()]
                    .into_iter()
                    .flatten()
                {
                    ui.colored_label(ui.visuals().error_fg_color, error.to_owned());
                }
            }
            self.c.pane(ui, *pane);
        });
        UiResponse::None
    }

    fn tab_title_for_pane(&mut self, pane: &Pane) -> egui::WidgetText {
        pane.title().into()
    }

    /// The library holds ☰, the only way to open the others again.
    fn is_tab_closable(&self, tiles: &Tiles<Pane>, tile: TileId) -> bool {
        matches!(tiles.get(tile), Some(Tile::Pane(p)) if *p != Pane::Library)
    }

    /// A tab of the main window floats from its menu.
    fn on_tab_button(
        &mut self,
        _: &mut Tiles<Pane>,
        tile: TileId,
        response: egui::Response,
    ) -> egui::Response {
        if response.clicked() || response.drag_started() {
            self.touched = Some(tile);
        }
        if self.host == Host::Main {
            let mut asked = false;
            float::menu(&response, &mut asked);
            if asked {
                self.float = Some(tile);
            }
        }
        response
    }

    fn tab_bar_height(&self, _: &egui::Style) -> f32 {
        TAB_BAR
    }

    fn gap_width(&self, _: &egui::Style) -> f32 {
        GAP
    }

    fn simplification_options(&self) -> egui_tiles::SimplificationOptions {
        simplification()
    }

    fn is_tab_bar_visible(&self, tile: TileId, _: &egui_tiles::Tabs) -> bool {
        !self.collapse.folded(tile)
    }

    fn tab_bar_left_ui(
        &mut self,
        tiles: &Tiles<Pane>,
        ui: &mut egui::Ui,
        tile: TileId,
        _: &egui_tiles::Tabs,
    ) {
        self.fold_control(tiles, ui, tile);
    }

    fn is_container_resizable(&self, _: &Tiles<Pane>, tile: TileId) -> bool {
        self.collapse.resizable(tile)
    }

    fn cycle_tabs_with_keyboard(&self) -> bool {
        self.collapse.cycle_tabs()
    }
}

/// Draws the tree of `host` in `ui`, then follows what was clicked in it; returns the panes
/// drawn.
pub(super) fn draw(ui: &mut egui::Ui, c: &mut impl Contents, host: Host) -> Vec<Pane> {
    let Some(mut tree) = c.dock().lend(host) else {
        return vec![];
    };
    let mut panes = Panes {
        c,
        host,
        drawn: vec![],
        touched: None,
        float: None,
        collapse: collapse::Frame::default(),
    };
    panes.fold(&mut tree, ui, GAP);
    tree.ui(&mut panes, ui);
    let (toggle, header) = panes.unfold_shares(&mut tree);
    let (drawn, touched, float) = (panes.drawn, panes.touched, panes.float);
    tree.simplify(&simplification());
    let pressed = touched.and_then(|t| tree.tiles.parent_of(t)).or(header);
    let dock = c.dock();
    dock.give_back(host, tree);
    if float.is_some() {
        dock.floated = float;
    }
    collapse::after(ui, dock, host, toggle, pressed);
    drawn
}

/// Draws `pane` off the window, unseen and disabled, so its keys still work while hidden.
pub(super) fn unseen(ui: &mut egui::Ui, c: &mut impl Contents, pane: Pane) {
    let size = ui.ctx().content_rect().size();
    let rect = egui::Rect::from_min_size(egui::pos2(-size.x - 1000.0, 0.0), size);
    let mut hidden = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("unseen_pane", pane))
            .max_rect(rect)
            .invisible(),
    );
    c.pane(&mut hidden, pane);
}
