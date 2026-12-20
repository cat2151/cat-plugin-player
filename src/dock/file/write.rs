//! The layout as the text of `layout-auto.toml`.
use super::{Dock, FOLDED, Pane, foldable, view_name};
use eframe::egui;
use egui_tiles::{Container, LinearDir, Tile, TileId, Tiles};

/// `folded_tabs` first, as keys of the top table must come before its tables.
pub(in crate::dock) fn write(dock: &Dock) -> String {
    let folded: Vec<_> = foldable(dock)
        .filter(|(members, _)| dock.folded.contains(members))
        .map(|(_, identity)| identity)
        .collect();
    let mut text = String::new();
    if !folded.is_empty() {
        text += &format!("{FOLDED} = {}\n", toml::Value::Array(folded));
    }
    let views: Vec<_> = super::VIEWS.iter().map(|(name, _)| *name).collect();
    text += &format!("# view: {}\n", views.join(", "));
    let tiles = &dock.tree.tiles;
    if let Some(root) = dock.tree.root.and_then(|root| node(tiles, root)) {
        text += &format!("\n[root]\n{root}\n");
    }
    for float in &dock.floating {
        let tiles = &float.tree.tiles;
        let Some(body) = float.tree.root.and_then(|root| node(tiles, root)) else {
            continue;
        };
        text += &format!("\n[[window]]\n{body}\n");
        if let Some(rect) = dock.seen.get(&float.id).or(dock.placed.get(&float.id)) {
            text += &place(*rect);
        }
    }
    text
}

fn place(rect: egui::Rect) -> String {
    format!(
        "x = {}\ny = {}\nwidth = {}\nheight = {}\n",
        rect.min.x.round(),
        rect.min.y.round(),
        rect.width().round(),
        rect.height().round()
    )
}

/// One tile as the keys of a table (`view = ...`, `row = [...]`); tabs of one pane are
/// written as the pane.
fn node(tiles: &Tiles<Pane>, id: TileId) -> Option<String> {
    let entry =
        |child: TileId, extra: String| node(tiles, child).map(|b| format!("{{ {extra}{b} }}"));
    Some(match tiles.get(id)? {
        Tile::Pane(pane) => format!("view = {}", toml::Value::String(view_name(*pane).into())),
        Tile::Container(Container::Tabs(tabs)) => {
            if let [only] = tabs.children[..] {
                return node(tiles, only);
            }
            let children: Vec<_> = (tabs.children.iter())
                .filter_map(|&child| {
                    let active = tabs.active == Some(child);
                    entry(child, if active { "active = true, " } else { "" }.into())
                })
                .collect();
            list("tabs", &children)?
        }
        Tile::Container(Container::Linear(linear)) => {
            let (key, share) = match linear.dir {
                LinearDir::Horizontal => ("row", "width"),
                LinearDir::Vertical => ("column", "height"),
            };
            let children: Vec<_> = (linear.children.iter())
                .filter_map(|&child| {
                    let value = (linear.shares[child] * 100.0).round() / 100.0;
                    entry(child, format!("{share} = {value}, "))
                })
                .collect();
            list(key, &children)?
        }
        Tile::Container(Container::Grid(grid)) => {
            let children: Vec<_> = (grid.children())
                .filter_map(|&child| entry(child, String::new()))
                .collect();
            list("grid", &children)?
        }
    })
}

/// `key = [...]`, one child a line; none without children.
fn list(key: &str, children: &[String]) -> Option<String> {
    if children.is_empty() {
        return None;
    }
    let lines: Vec<_> = (children.iter())
        .map(|child| format!("  {},\n", child.replace('\n', "\n  ")))
        .collect();
    Some(format!("{key} = [\n{}]", lines.concat()))
}
