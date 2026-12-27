//! Virtual multi-column effect rows: plugin and kind tints, taken plugins dimmed.
use super::*;
use crate::{
    effect_catalog::Candidate,
    patch_browser_ui::{cell_response, hover_tooltip, paint_cell, row_colors},
};

/// Horizontal space between a cell edge and its label.
const LABEL_INSET: f32 = 6.0;
const PLAYING: &str = "▶ ";

struct LabelStyle<'a> {
    tints: (Option<usize>, Option<usize>),
    mixed: bool,
    qualifier: Option<&'a str>,
}

impl EffectBrowser {
    pub(super) fn rows(&mut self, ui: &mut egui::Ui, view: &View) {
        let count = self.results.len().to_string();
        ui.label(render("effect_results", &[("count", &count)]));
        if self.results.is_empty() {
            ui.label(t("effect_no_results"));
        }
        let row_height = ui.text_style_height(&egui::TextStyle::Body) + 6.0;
        let rows: Vec<_> = self.results.iter().map(|&i| &self.candidates[i]).collect();
        let tints = tints(&rows);
        let mixed = tints.iter().any(|(plugin, _)| plugin.is_some());
        let qualifiers = if self.fit_columns && !mixed {
            let category_selected = self
                .categories
                .get(self.category)
                .is_some_and(|name| name != crate::effect_browser::ALL);
            let kind_selected = self
                .kinds
                .get(self.kind)
                .is_some_and(|name| name != crate::effect_browser::ALL);
            qualifiers(&rows, category_selected, kind_selected)
        } else {
            vec![None; rows.len()]
        };
        let cell = if self.fit_columns {
            widest(ui, &rows, mixed, &qualifiers) + 2.0 * LABEL_INSET
        } else {
            240.0
        };
        // Reserve scrollbar space so a column never disappears when scrolling starts.
        let gap = ui.spacing().item_spacing.x;
        let width = (ui.available_width() - ui.spacing().scroll.bar_width - gap).max(1.0);
        let columns = ((width + gap) / (cell + gap)).floor().max(1.0) as usize;
        let resized = self.list_columns != columns;
        self.list_columns = columns;
        let cell_width = (width - gap * (columns - 1) as f32) / columns as f32;
        let total_rows = self.results.len().div_ceil(columns);
        let height = ui.available_height().max(0.0);
        let stride = row_height + ui.spacing().item_spacing.y;
        let content_height = (total_rows as f32 * stride - ui.spacing().item_spacing.y).max(0.0);
        let max_offset = (content_height - height).max(0.0);
        // ScrollArea salts its id with this IdSalt, not with the string itself.
        let id = ui.make_persistent_id(egui::IdSalt::new("effect_rows"));
        let mut offset = egui::scroll_area::State::load(ui.ctx(), id)
            .map_or(0.0, |state| state.clamped_offset().y)
            .clamp(0.0, max_offset);
        if self.scroll_to_selected || resized {
            if let Some(cell) = self
                .selected
                .and_then(|index| self.results.iter().position(|&item| item == index))
            {
                let top = (cell / columns) as f32 * stride;
                let bottom = top + row_height;
                // Reveal only the hidden portion; never align an already visible row to the top.
                if top < offset {
                    offset = top;
                } else if bottom > offset + height {
                    offset = bottom - height;
                }
            }
            self.scroll_to_selected = false;
        }
        let applied = self.applied_in_target();
        let mut select = None;
        let mut hover = None;
        // egui springs an offset past last frame's end back toward it, so a reveal set just
        // after the list grew would drift off its row.
        let rubber_band =
            std::mem::replace(&mut ui.spacing_mut().scroll.kinetic.rubber_band, false);
        egui::ScrollArea::vertical()
            .id_salt("effect_rows")
            .max_height(height)
            .vertical_scroll_offset(offset.clamp(0.0, max_offset))
            .auto_shrink([false, false])
            .show_rows(ui, row_height, total_rows, |ui, range| {
                for row in range {
                    ui.horizontal(|ui| {
                        for cell in row * columns..((row + 1) * columns).min(rows.len()) {
                            let index = self.results[cell];
                            let candidate = rows[cell];
                            let response =
                                cell_response(ui, "effect_cell", index, cell_width, row_height);
                            paint_cell(ui, &response, self.selected == Some(index), None);
                            let taken = view.taken.contains(&candidate.plugin_id);
                            let playing = applied.is_some_and(|applied| {
                                crate::effect_browser::same(applied, candidate)
                            });
                            paint_row(
                                ui,
                                &response,
                                candidate,
                                LabelStyle {
                                    tints: tints[cell],
                                    mixed,
                                    qualifier: qualifiers[cell].as_deref(),
                                },
                                taken,
                                playing,
                            );
                            if response.hovered() {
                                hover =
                                    Some(hover_tooltip(&response, index, self.hover_since, || {
                                        let mut text = details(candidate);
                                        if taken {
                                            text.push('\n');
                                            text.push_str(&render(
                                                "effect_taken",
                                                &[("plugin", &candidate.plugin_name)],
                                            ));
                                        }
                                        text
                                    }));
                            }
                            if response.clicked() {
                                select = Some(index);
                            }
                        }
                    });
                }
            });
        ui.spacing_mut().scroll.kinetic.rubber_band = rubber_band;
        self.hover_since = hover;
        if let Some(index) = select {
            self.select(index);
            // Pointer selection already targets a visible cell.
            self.scroll_to_selected = false;
        }
    }
}

/// Palette slots per row: plugin when several plugins are listed, kind when kinds differ.
fn tints(rows: &[&Candidate]) -> Vec<(Option<usize>, Option<usize>)> {
    let plugins = row_colors::slots(rows.iter().map(|c| Some(&c.plugin_id)).collect());
    let kinds = row_colors::slots(rows.iter().map(|c| Some(&c.kind)).collect());
    (0..rows.len())
        .map(|at| {
            (
                plugins.as_ref().and_then(|slots| slots[at]),
                kinds.as_ref().and_then(|slots| slots[at]),
            )
        })
        .collect()
}

/// Unselected facets that distinguish the current results.
fn qualifiers(
    rows: &[&Candidate],
    category_selected: bool,
    kind_selected: bool,
) -> Vec<Option<String>> {
    let distinct = |values: Vec<&str>| {
        values
            .into_iter()
            .filter(|value| !value.is_empty())
            .collect::<std::collections::HashSet<_>>()
            .len()
            > 1
    };
    let show_category =
        !category_selected && distinct(rows.iter().map(|row| row.category.as_str()).collect());
    let show_kind = !kind_selected && distinct(rows.iter().map(|row| row.kind.as_str()).collect());
    rows.iter()
        .map(|row| {
            let values = [
                show_category.then_some(row.category.as_str()),
                show_kind.then_some(row.kind.as_str()),
            ]
            .into_iter()
            .flatten()
            .filter(|value| !value.is_empty())
            .collect::<Vec<_>>();
            (!values.is_empty()).then(|| values.join(" / "))
        })
        .collect()
}

fn paint_row(
    ui: &egui::Ui,
    response: &egui::Response,
    candidate: &Candidate,
    style: LabelStyle<'_>,
    taken: bool,
    playing: bool,
) {
    let LabelStyle {
        tints: (plugin, kind),
        mixed,
        qualifier,
    } = style;
    // Fixed-height virtual rows must not expand when a name wraps.
    crate::japanese_font::add_for_text(ui.ctx(), &candidate.name);
    if mixed {
        crate::japanese_font::add_for_text(ui.ctx(), &candidate.plugin_name);
    }
    let inner = response.rect.shrink2(egui::vec2(LABEL_INSET, 1.0));
    let painter = ui.painter().with_clip_rect(inner);
    let dark = ui.visuals().dark_mode;
    let plain = ui.visuals().text_color();
    let weak = ui.visuals().weak_text_color();
    let paint = |slot: Option<usize>, dim_taken: bool| {
        if taken && dim_taken {
            weak
        } else {
            slot.map_or(plain, |slot| row_colors::color(slot, dark))
        }
    };
    let font = egui::TextStyle::Body.resolve(ui.style());
    let marker = if playing { PLAYING } else { "" };
    let (prefix, name) = ui.fonts_mut(|fonts| {
        let fonts = std::cell::RefCell::new(fonts);
        let char_width = |c| fonts.borrow_mut().glyph_width(&font, c);
        let qualifier_width = qualifier.map_or(0.0, |text| {
            (text.chars().chain(" · ".chars()))
                .map(char_width)
                .sum::<f32>()
        });
        let room = inner.width() - marker.chars().map(char_width).sum::<f32>() - qualifier_width;
        let plugin = mixed.then_some(candidate.plugin_name.as_str());
        label::fit(plugin, &candidate.name, room, char_width)
    });
    let mut job = egui::text::LayoutJob::default();
    for (text, color) in [
        (marker, paint(None, true)),
        (prefix.as_str(), paint(plugin, true)),
        (qualifier.unwrap_or_default(), plain),
        (qualifier.map_or("", |_| " · "), plain),
        (name.as_str(), paint(kind, false)),
    ] {
        job.append(text, 0.0, egui::TextFormat::simple(font.clone(), color));
    }
    let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
    let top = response.rect.center().y - galley.size().y / 2.0;
    painter.galley(egui::pos2(inner.left(), top), galley, plain);
}

/// Width of the longest whole label in `rows`, the playing marker included.
fn widest(ui: &egui::Ui, rows: &[&Candidate], mixed: bool, qualifiers: &[Option<String>]) -> f32 {
    let font = egui::TextStyle::Body.resolve(ui.style());
    ui.fonts_mut(|fonts| {
        let fonts = std::cell::RefCell::new(fonts);
        let width = |text: &str| {
            text.chars()
                .map(|c| fonts.borrow_mut().glyph_width(&font, c))
                .sum::<f32>()
        };
        let plugin = |candidate: &Candidate| {
            if mixed {
                width(&candidate.plugin_name) + width(label::PLUGIN_SEPARATOR)
            } else {
                0.0
            }
        };
        width(PLAYING)
            + rows
                .iter()
                .zip(qualifiers)
                .map(|(candidate, qualifier)| {
                    plugin(candidate)
                        + qualifier
                            .as_deref()
                            .map_or(0.0, |text| width(text) + width(" · "))
                        + width(&candidate.name)
                })
                .fold(0.0, f32::max)
    })
}

fn details(candidate: &Candidate) -> String {
    let facets = render(
        "effect_detail",
        &[("category", &candidate.category), ("kind", &candidate.kind)],
    );
    format!(
        "{}\n{}\n{facets}",
        candidate.preset.display,
        candidate.preset.path.display(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::effect_browser::tests::candidate;

    #[test]
    fn qualifiers_use_only_unselected_facets_that_vary() {
        let rows = [
            candidate("Surge", "Hall", "Space", "Reverb"),
            candidate("Surge", "Plate", "Space", "Plate"),
            candidate("Surge", "Echo", "Time", "Delay"),
        ];
        let refs: Vec<_> = rows.iter().collect();

        assert_eq!(
            qualifiers(&refs, false, false),
            [
                Some("Space / Reverb".into()),
                Some("Space / Plate".into()),
                Some("Time / Delay".into())
            ]
        );
        assert_eq!(
            qualifiers(&refs, false, true),
            [
                Some("Space".into()),
                Some("Space".into()),
                Some("Time".into())
            ]
        );
        assert_eq!(
            qualifiers(&refs, true, false),
            [
                Some("Reverb".into()),
                Some("Plate".into()),
                Some("Delay".into())
            ]
        );
    }

    #[test]
    fn hover_details_are_in_japanese() {
        let hall = candidate("Surge", "Hall", "Space", "Reverb");
        let text = crate::i18n::testing::japanese(|| {
            details(&hall) + "\n" + &render("effect_taken", &[("plugin", "Surge")])
        });
        assert_eq!(
            text,
            "Surge: Hall\nX:/presets/Surge/Hall\nカテゴリ: Space / 種類: Reverb\nSurge は別の枠で接続済み"
        );
        assert_eq!(
            details(&hall),
            "Surge: Hall\nX:/presets/Surge/Hall\nCategory: Space / Kind: Reverb"
        );
    }

    #[test]
    fn no_qualifier_when_the_remaining_facets_do_not_distinguish_results() {
        let rows = [
            candidate("Surge", "Hall", "Space", "Reverb"),
            candidate("Surge", "Room", "Space", "Reverb"),
        ];
        let refs: Vec<_> = rows.iter().collect();

        assert_eq!(qualifiers(&refs, false, false), [None, None]);
        assert_eq!(qualifiers(&refs, false, true), [None, None]);
    }
}
