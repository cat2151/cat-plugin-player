//! Folding a tab group into a strip, and moving between groups: F6 / Shift+F6 to the next /
//! previous open group, Ctrl+F6 folds the focused one, Ctrl+Shift+F6 finds one by name. Both
//! work only while there are two groups or more. The window's other keys do not follow the
//! focused group.
use super::{
    Contents, Dock, Host, Pane, TAB_BAR,
    finder::{Action, Finder},
    geometry::{self, Group, Side},
    panes::Panes,
};
use crate::i18n::t;
use eframe::egui;
use egui_tiles::{TileId, Tiles, Tree};
use std::collections::HashSet;

/// The groups of one frame and what was clicked on them.
#[derive(Default)]
pub(super) struct Frame {
    groups: Vec<Group>,
    folded: HashSet<TileId>,
    geometry: geometry::Geometry,
    /// The chevron or strip clicked.
    toggle: Option<TileId>,
    /// The tab bar pressed off its chevron.
    header: Option<TileId>,
    hovered_fold: bool,
}

impl Frame {
    pub(super) fn folded(&self, tile: TileId) -> bool {
        self.folded.contains(&tile)
    }

    pub(super) fn resizable(&self, tile: TileId) -> bool {
        !self.geometry.fixed.contains(&tile)
    }

    /// Ctrl+Tab over a strip would switch a tab no one sees.
    pub(super) fn cycle_tabs(&self) -> bool {
        !self.hovered_fold
    }
}

/// The folded among `groups`; none while there is one group.
fn folded_tiles(groups: &[Group], folded: &HashSet<Vec<Pane>>) -> HashSet<TileId> {
    if groups.len() < 2 {
        return HashSet::new();
    }
    (groups.iter())
        .filter(|g| folded.contains(&g.members))
        .map(|g| g.tile)
        .collect()
}

/// The open group after (or before) `from`, the first (or last) when `from` is none.
fn step_from(
    groups: &[Group],
    folded: &HashSet<TileId>,
    from: Option<TileId>,
    reverse: bool,
) -> Option<TileId> {
    let len = groups.len();
    let index = groups.iter().position(|g| Some(g.tile) == from);
    (1..=len)
        .map(|step| match (index, reverse) {
            (Some(i), false) => (i + step) % len,
            (Some(i), true) => (i + len - step) % len,
            (None, false) => step - 1,
            (None, true) => len - step,
        })
        .map(|i| groups[i].tile)
        .find(|t| !folded.contains(t))
}

impl Dock {
    fn group_in(&self, host: Host, pane: Pane) -> Option<TileId> {
        let tiles = &self.tree_of(host)?.tiles;
        tiles.parent_of(tiles.find_pane(&pane)?)
    }

    fn focus_of(&self, host: Host) -> Option<TileId> {
        match host {
            Host::Main => self.focus,
            Host::Float(id) => self.floating.iter().find(|f| f.id == id)?.focus,
        }
    }

    fn set_focus(&mut self, host: Host, tabs: Option<TileId>) {
        match host {
            Host::Main => self.focus = tabs,
            Host::Float(id) => {
                if let Some(float) = self.floating.iter_mut().find(|f| f.id == id) {
                    float.focus = tabs;
                }
            }
        }
    }

    fn groups_in(&self, host: Host) -> Vec<Group> {
        self.tree_of(host).map(geometry::groups).unwrap_or_default()
    }

    /// The group of `host` that F6 moves from and Ctrl+F6 folds or unfolds: the one last
    /// focused, folded or not, else the library's or the first while open; none while every
    /// group is folded and none was focused.
    fn focused_group_in(&self, host: Host) -> Option<TileId> {
        let groups = self.groups_in(host);
        let folded = folded_tiles(&groups, &self.folded);
        let open = |t: &TileId| !folded.contains(t);
        (self
            .focus_of(host)
            .filter(|t| groups.iter().any(|g| g.tile == *t)))
        .or_else(|| self.group_in(host, Pane::Library).filter(open))
        .or_else(|| groups.iter().map(|g| g.tile).find(|t| !folded.contains(t)))
    }

    /// The active pane of the focused group of `host`.
    #[cfg(test)]
    pub(super) fn focused(&self, host: Host) -> Option<Pane> {
        let tiles = &self.tree_of(host)?.tiles;
        let Some(egui_tiles::Container::Tabs(tabs)) =
            tiles.get_container(self.focused_group_in(host)?)
        else {
            return None;
        };
        let active = tabs.active.or(tabs.children.first().copied())?;
        tiles.get_pane(&active).copied()
    }

    /// Whether the group holding `pane` is drawn as a strip.
    #[cfg(test)]
    pub(super) fn is_folded(&self, pane: Pane) -> bool {
        let Some(host) = self.host_of(pane) else {
            return false;
        };
        let group = self.group_in(host, pane);
        folded_tiles(&self.groups_in(host), &self.folded)
            .iter()
            .any(|t| Some(*t) == group)
    }

    pub(super) fn finding(&self) -> bool {
        self.finder.is_some()
    }

    /// F6 / Shift+F6.
    fn step(&mut self, host: Host, reverse: bool) {
        let groups = self.groups_in(host);
        let folded = folded_tiles(&groups, &self.folded);
        if let Some(next) = step_from(&groups, &folded, self.focused_group_in(host), reverse) {
            self.set_focus(host, Some(next));
        }
    }

    /// Folds or unfolds `tile` of `host`; the focus stays, so Ctrl+F6 again unfolds it.
    fn toggle_fold(&mut self, host: Host, tile: TileId) {
        let groups = self.groups_in(host);
        if groups.len() < 2 {
            return;
        }
        let Some(group) = groups.iter().find(|g| g.tile == tile) else {
            return;
        };
        if !self.folded.remove(&group.members) {
            self.folded.insert(group.members.clone());
        }
    }

    /// Ctrl+F6. The group becomes the focused one even when it was only the default, so the
    /// next Ctrl+F6 unfolds it instead of folding the group the default falls to.
    fn fold_focused(&mut self, host: Host) {
        if let Some(tile) = self.focused_group_in(host) {
            self.set_focus(host, Some(tile));
            self.toggle_fold(host, tile);
        }
    }

    /// Ctrl+Shift+F6.
    fn find(&mut self, host: Host) {
        if self.groups_in(host).len() > 1 {
            self.finder = Some((host, Finder::default()));
        }
    }

    /// Unfolds the group holding `pane`, and forgets a fold of it alone.
    pub(super) fn unfold(&mut self, pane: Pane) {
        let found = self
            .host_of(pane)
            .and_then(|h| Some((self.tree_of(h)?, self.group_in(h, pane)?)));
        if let Some((tree, group)) = found {
            let mut members = vec![];
            super::collect_panes(&tree.tiles, group, &mut members);
            members.sort_unstable();
            self.folded.remove(&members);
        }
        self.folded.remove(&vec![pane]);
    }

    /// Forgets the finder of a window gone.
    pub(super) fn prune_finder(&mut self) {
        if (self.finder.as_ref()).is_some_and(|(host, _)| self.tree_of(*host).is_none()) {
            self.finder = None;
        }
    }
}

/// Takes this frame's F6 keys of the window `host`, unless a menu or the finder has the keys.
pub(super) fn keys(ctx: &egui::Context, c: &mut impl Contents, host: Host) {
    if egui::Popup::is_any_open(ctx) || c.dock().finding() || !c.dock_keys(ctx) {
        return;
    }
    let taken = ctx.input_mut(|i| {
        let mut taken = vec![];
        i.events.retain(|e| match e {
            egui::Event::Key {
                key: egui::Key::F6,
                pressed,
                repeat,
                modifiers,
                ..
            } => {
                if *pressed && !*repeat {
                    taken.push(*modifiers);
                }
                false
            }
            _ => true,
        });
        taken
    });
    let dock = c.dock();
    for m in taken {
        if m.alt {
            continue;
        }
        match (m.ctrl || m.command, m.shift) {
            (false, false) => dock.step(host, false),
            (false, true) => dock.step(host, true),
            (true, false) => dock.fold_focused(host),
            (true, true) => dock.find(host),
        }
    }
}

impl<C: Contents> Panes<'_, C> {
    /// Finds the groups and gives the folded ones a strip's length, before `Tree::ui`.
    pub(super) fn fold(&mut self, tree: &mut Tree<Pane>, ui: &egui::Ui, gap: f32) {
        let groups = geometry::groups(tree);
        let folded = folded_tiles(&groups, &self.c.dock().folded);
        let geometry = geometry::apply(tree, &folded, ui.available_size(), TAB_BAR, gap);
        self.collapse = Frame {
            groups,
            folded,
            geometry,
            ..Frame::default()
        };
    }

    /// Puts back the shares and returns the toggled group and the pressed tab bar.
    pub(super) fn unfold_shares(
        &mut self,
        tree: &mut Tree<Pane>,
    ) -> (Option<TileId>, Option<TileId>) {
        let frame = std::mem::take(&mut self.collapse);
        geometry::restore(tree, frame.geometry);
        (frame.toggle, frame.header)
    }

    /// Draws the strip of a folded group in place of its pane; `false` when it is open.
    pub(super) fn strip(&mut self, ui: &mut egui::Ui, tile: TileId, pane: Pane) -> bool {
        let found = self.collapse.groups.iter().find(|g| g.active == tile);
        let Some((group, side)) = found.map(|g| (g.tile, g.side)) else {
            return false;
        };
        if !self.collapse.folded(group) {
            return false;
        }
        let mut rect = ui.max_rect();
        self.collapse.hovered_fold |= ui.rect_contains_pointer(rect);
        match side {
            Side::Top => rect.set_height(rect.height().min(TAB_BAR)),
            Side::Left | Side::Right => rect.set_width(rect.width().min(TAB_BAR)),
        }
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, ui.visuals().extreme_bg_color);
        let response = ui.interact(rect, ui.scope_id().with("unfold"), egui::Sense::click());
        let title = pane.title();
        let button = egui::Rect::from_min_size(rect.min, egui::Vec2::splat(TAB_BAR));
        chevron(ui, &painter, &response, button, side, true);
        if side == Side::Top {
            painter.text(
                egui::pos2(button.right() + 4.0, rect.center().y),
                egui::Align2::LEFT_CENTER,
                title,
                egui::TextStyle::Button.resolve(ui.style()),
                ui.visuals().text_color(),
            );
            response.clone().on_hover_text(t("dock_unfold"));
        } else {
            side_title(ui, &painter, rect, button.bottom(), title);
            response
                .clone()
                .on_hover_text(format!("{title}\n{}", t("dock_unfold")));
        }
        if response.clicked() {
            self.collapse.toggle = Some(group);
        }
        true
    }

    /// The chevron at the left of a tab bar.
    pub(super) fn fold_control(&mut self, tiles: &Tiles<Pane>, ui: &mut egui::Ui, tile: TileId) {
        if self.collapse.groups.len() < 2 {
            return;
        }
        let Some(side) = (self.collapse.groups.iter())
            .find(|g| g.tile == tile)
            .map(|g| g.side)
        else {
            return;
        };
        let (button, response) =
            ui.allocate_exact_size(egui::Vec2::splat(TAB_BAR), egui::Sense::click());
        chevron(ui, ui.painter(), &response, button, side, false);
        if response.on_hover_text(t("dock_fold")).clicked() {
            self.collapse.toggle = Some(tile);
        }
        if let Some(mut header) = tiles.rect(tile) {
            header.set_height(TAB_BAR);
            let pressed_off_button = ui.input(|i| {
                i.pointer.primary_pressed()
                    && i.pointer
                        .interact_pos()
                        .is_some_and(|p| !button.contains(p))
            });
            if pressed_off_button && ui.rect_contains_pointer(header) {
                self.collapse.header = Some(tile);
            }
        }
    }
}

/// Follows the clicks of the frame of `host`, shows its finder, and frames its focused group
/// once a group was focused.
pub(super) fn after(
    ui: &egui::Ui,
    dock: &mut Dock,
    host: Host,
    toggle: Option<TileId>,
    pressed: Option<TileId>,
) {
    let ctx = ui.ctx();
    if let Some(tile) = pressed {
        dock.set_focus(host, Some(tile));
    }
    if let Some(tile) = toggle {
        dock.toggle_fold(host, tile);
        ctx.request_repaint();
    }
    find(ctx, dock, host);
    let Some(tree) = dock.tree_of(host) else {
        return;
    };
    if geometry::groups(tree).len() < 2 || dock.focus_of(host).is_none() {
        return;
    }
    let rect = (dock.focused_group_in(host)).and_then(|t| tree.tiles.rect(t));
    if let Some(rect) = rect {
        let color = ctx.global_style().visuals.selection.stroke.color;
        ui.painter().rect_stroke(
            rect,
            2.0,
            egui::Stroke::new(1.5, color),
            egui::StrokeKind::Inside,
        );
    }
}

fn find(ctx: &egui::Context, dock: &mut Dock, host: Host) {
    let Some((at, mut finder)) = dock.finder.take() else {
        return;
    };
    if at != host {
        dock.finder = Some((at, finder));
        return;
    }
    let groups = dock.groups_in(host);
    if groups.len() < 2 {
        return;
    }
    let Some(tree) = dock.tree_of(host) else {
        return;
    };
    let entries: Vec<_> = (groups.iter())
        .filter_map(|g| Some((g.tile, tree.tiles.get_pane(&g.active)?.title().to_owned())))
        .collect();
    match finder.show(ctx, &entries) {
        Action::Wait => dock.finder = Some((host, finder)),
        Action::Close => {}
        Action::Toggle(tile) => {
            dock.toggle_fold(host, tile);
            ctx.request_repaint();
        }
    }
}

fn side_title(ui: &egui::Ui, painter: &egui::Painter, strip: egui::Rect, below: f32, title: &str) {
    let padding = 4.0;
    let top = below + padding;
    let length = strip.bottom() - top - padding;
    if length <= 0.0 {
        return;
    }
    let font = egui::TextStyle::Button.resolve(ui.style());
    let color = ui.visuals().text_color();
    let mut job = egui::text::LayoutJob::simple_singleline(title.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(length);
    let galley = painter.layout_job(job);
    let pos = egui::pos2(strip.center().x + galley.size().y * 0.5, top);
    painter.add(
        egui::epaint::TextShape::new(pos, galley, color).with_angle(std::f32::consts::FRAC_PI_2),
    );
}

/// The fold button's chevron, turned by the side of the group and by whether it is folded.
fn chevron(
    ui: &egui::Ui,
    painter: &egui::Painter,
    response: &egui::Response,
    button: egui::Rect,
    side: Side,
    folded: bool,
) {
    use std::f32::consts::FRAC_PI_2;
    let angle = match (side, folded) {
        (Side::Top, false) => 0.0,
        (Side::Left, false) | (Side::Right, true) => FRAC_PI_2,
        (Side::Top | Side::Left, true) | (Side::Right, false) => -FRAC_PI_2,
    };
    let visual = ui.style().interact(response);
    let half = button.height() * 0.2 + visual.expansion;
    let rotate = egui::emath::Rot2::from_angle(angle);
    let points = [(-half, -half * 0.5), (0.0, half * 0.5), (half, -half * 0.5)]
        .map(|(x, y)| button.center() + rotate * egui::vec2(x, y));
    painter.add(egui::Shape::line(
        points.to_vec(),
        egui::Stroke::new(1.75, visual.fg_stroke.color),
    ));
}
