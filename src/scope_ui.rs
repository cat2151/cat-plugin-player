//! Oscilloscope controls and stereo drawing.
use crate::i18n::{render, t};
use crate::{App, scope, scope_trigger::Trigger};
use eframe::egui;

pub struct ScopeUi {
    cycles: u8,
    trigger: Trigger,
    guides: bool,
    show_labels: bool,
}

impl Default for ScopeUi {
    fn default() -> Self {
        Self {
            cycles: 4,
            trigger: Trigger::Similarity,
            guides: false,
            show_labels: false,
        }
    }
}

impl ScopeUi {
    fn menu_keys(&mut self, ctx: &egui::Context) {
        let [labels, cycles, trigger, guides] =
            [egui::Key::A, egui::Key::C, egui::Key::Z, egui::Key::G]
                .map(|key| crate::main_menu::Menu::Analysis.take(ctx, key));
        let scope = self;
        if labels {
            scope.show_labels = !scope.show_labels;
        }
        if cycles {
            scope.cycles = match scope.cycles {
                1 => 2,
                2 => 4,
                4 => 8,
                _ => 1,
            };
        }
        if trigger {
            scope.trigger = match scope.trigger {
                Trigger::ZeroCross => Trigger::Similarity,
                Trigger::Similarity => Trigger::ZeroCross,
            };
        }
        if guides {
            scope.guides = !scope.guides;
        }
    }

    /// The labels and the ☰ above the oscilloscope.
    fn header(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.horizontal_wrapped(|ui| {
            if self.show_labels {
                ui.label(t("analysis_scope"));
                ui.colored_label(egui::Color32::LIGHT_GREEN, "L");
                ui.colored_label(egui::Color32::LIGHT_BLUE, "R");
            }
            crate::main_menu::Menu::Analysis.button(ui, |ui| {
                self.menu_keys(ctx);
                ui.checkbox(&mut self.show_labels, t("analysis_labels"));
                ui.separator();
                ui.label(t("analysis_cycles"));
                ui.horizontal(|ui| {
                    for cycles in [1, 2, 4, 8] {
                        let text =
                            render("analysis_cycle_count", &[("cycles", &cycles.to_string())]);
                        ui.selectable_value(&mut self.cycles, cycles, text);
                    }
                });
                ui.label(t("analysis_trigger"));
                ui.horizontal(|ui| {
                    let zero_cross = t("analysis_zero_cross");
                    ui.selectable_value(&mut self.trigger, Trigger::ZeroCross, zero_cross);
                    let similarity = t("analysis_similarity");
                    ui.selectable_value(&mut self.trigger, Trigger::Similarity, similarity);
                });
                ui.separator();
                ui.checkbox(&mut self.guides, t("analysis_guides"));
            });
        });
    }
}

/// `wave` is `(note, milliseconds)` of the drawn waveform.
fn wave_status(ui: &mut egui::Ui, wave: Option<(u8, f64)>, has_scope: bool) {
    ui.label(match wave {
        Some((note, ms)) => render(
            "analysis_note",
            &[("note", &note.to_string()), ("ms", &format!("{ms:.2}"))],
        ),
        None if has_scope => t("analysis_waiting").to_owned(),
        None => t("analysis_no_audio").to_owned(),
    });
}

impl App {
    /// `stacked` puts the views one below another instead of side by side.
    pub(crate) fn analysis_contents(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        stacked: bool,
    ) {
        if self.scope_ui.show_labels {
            ui.heading(t("analysis_heading"));
        }
        let scope = self
            .instances
            .iter()
            .find_map(|instance| instance.voice.as_ref().map(|voice| voice.scope()));
        let spectrum = scope.and_then(|scope| scope.spectrum());
        let lissajous = scope.and_then(|scope| scope.lissajous());
        let has_audio = scope.is_some();
        if stacked {
            crate::spectrum_ui::panel(
                ui,
                spectrum.as_deref(),
                has_audio,
                100.0,
                self.scope_ui.show_labels,
            );
            ui.separator();
            self.scope_contents(ui, ctx, 100.0);
            ui.separator();
            crate::lissajous_ui::panel(
                ui,
                lissajous.as_deref(),
                has_audio,
                150.0,
                self.scope_ui.show_labels,
            );
            crate::correlation_ui::panel(
                ui,
                lissajous.as_ref().and_then(|f| f.correlation),
                self.scope_ui.show_labels,
            );
        } else {
            ui.columns(3, |columns| {
                crate::spectrum_ui::panel(
                    &mut columns[0],
                    spectrum.as_deref(),
                    has_audio,
                    180.0,
                    self.scope_ui.show_labels,
                );
                self.scope_contents(&mut columns[1], ctx, 180.0);
                crate::lissajous_ui::panel(
                    &mut columns[2],
                    lissajous.as_deref(),
                    has_audio,
                    180.0,
                    self.scope_ui.show_labels,
                );
                crate::correlation_ui::panel(
                    &mut columns[2],
                    lissajous.as_ref().and_then(|f| f.correlation),
                    self.scope_ui.show_labels,
                );
            });
        }
        if has_audio {
            ctx.request_repaint_after(std::time::Duration::from_millis(50));
        }
    }

    fn scope_contents(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, plot_height: f32) {
        self.scope_ui.header(ui, ctx);
        let scope = self
            .instances
            .iter()
            .find_map(|instance| instance.voice.as_ref().map(|voice| voice.scope()));
        let frame = scope.and_then(|scope| {
            scope.configure(self.scope_ui.cycles, self.scope_ui.trigger);
            scope.display().filter(|f| {
                f.settings == scope::settings(self.scope_ui.cycles, self.scope_ui.trigger)
            })
        });
        if frame.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(1.0 / 60.0));
        }
        if self.scope_ui.show_labels {
            let wave = frame.as_ref().map(|frame| {
                let ms = 1000.0 * frame.samples.len() as f64 / f64::from(frame.sample_rate);
                (frame.note, ms)
            });
            wave_status(ui, wave, scope.is_some());
        }
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(ui.available_width(), plot_height),
            egui::Sense::hover(),
        );
        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, 0.0, egui::Color32::from_rgb(15, 20, 24));
        painter.line_segment(
            [
                egui::pos2(rect.left(), rect.center().y),
                egui::pos2(rect.right(), rect.center().y),
            ],
            egui::Stroke::new(1.0_f32, egui::Color32::DARK_GRAY),
        );
        if let Some(frame) = frame {
            let peak = display_peak(&frame.samples);
            let x = |j: usize| {
                rect.left()
                    + rect.width()
                        * (j as f64 / (frame.samples.len() - 1) as f64
                            + frame.shift_samples / frame.samples.len() as f64)
                            as f32
            };
            for (ch, color) in [egui::Color32::LIGHT_GREEN, egui::Color32::LIGHT_BLUE]
                .into_iter()
                .enumerate()
            {
                let points = frame
                    .samples
                    .iter()
                    .enumerate()
                    .map(|(i, s)| {
                        egui::pos2(
                            x(i),
                            rect.center().y
                                - normalized_amplitude(s[ch], peak) * rect.height() * 0.4,
                        )
                    })
                    .collect();
                painter.add(egui::Shape::line(points, egui::Stroke::new(1.0_f32, color)));
            }
            if self.scope_ui.guides {
                for j in &frame.markers {
                    painter.line_segment(
                        [
                            egui::pos2(x(*j), rect.top()),
                            egui::pos2(x(*j), rect.bottom()),
                        ],
                        egui::Stroke::new(1.0_f32, egui::Color32::LIGHT_RED),
                    );
                }
            }
        }
    }
}

// Use one peak for the displayed window so stereo balance is preserved.
fn display_peak(samples: &[[f32; 2]]) -> f32 {
    samples
        .iter()
        .flatten()
        .copied()
        .filter(|sample| sample.is_finite())
        .map(f32::abs)
        .fold(0.0, f32::max)
}

fn normalized_amplitude(sample: f32, peak: f32) -> f32 {
    if peak > 0.0 && sample.is_finite() {
        sample / peak
    } else {
        0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quiet_stereo_uses_shared_peak_and_preserves_balance() {
        let samples = [[-0.01, 0.005], [0.01, -0.0025]];
        let peak = display_peak(&samples);
        assert_eq!(normalized_amplitude(samples[0][0], peak), -1.0);
        assert_eq!(normalized_amplitude(samples[1][0], peak), 1.0);
        assert_eq!(normalized_amplitude(samples[0][1], peak), 0.5);
        assert_eq!(normalized_amplitude(samples[1][1], peak), -0.25);
    }

    /// The header with its ☰ open, then both status lines.
    fn draw_labels() -> egui::FullOutput {
        let ctx = egui::Context::default();
        let mut scope = ScopeUi {
            show_labels: true,
            ..Default::default()
        };
        crate::main_menu::Menu::Analysis.open(&ctx);
        let mut output = None;
        for _ in 0..2 {
            output = Some(crate::egui_frame::headless(ctx.run_ui(
                Default::default(),
                |ui| {
                    scope.header(ui, &ctx);
                    wave_status(ui, Some((60, 9.5)), true);
                    wave_status(ui, None, true);
                    wave_status(ui, None, false);
                },
            )));
        }
        output.unwrap()
    }

    #[test]
    fn the_scope_labels_and_menu_are_in_japanese() {
        crate::i18n::testing::japanese(|| {
            let output = draw_labels();
            let painted = crate::i18n::testing::painted_texts(&output);
            for text in [
                "オシロスコープ | 出力",
                "解析ラベル (A)",
                "4 周期",
                "類似度",
                "ノート 60 | 9.50 ms",
                "音の出る楽器を読み込むと波形が出る",
            ] {
                assert!(painted.iter().any(|p| p == text), "{text}: {painted:?}");
            }
            crate::i18n::testing::no_english(&output, &["analysis_"]);
        });
        let painted = crate::i18n::testing::painted_texts(&draw_labels());
        for text in ["Show analysis labels (A)", "4 cycles", "Note 60 | 9.50 ms"] {
            assert!(painted.iter().any(|p| p == text), "{text}: {painted:?}");
        }
    }

    #[test]
    fn silence_and_non_finite_samples_stay_on_center_line() {
        let samples = [[0.0, f32::NAN], [f32::INFINITY, f32::NEG_INFINITY]];
        let peak = display_peak(&samples);
        assert_eq!(peak, 0.0);
        for sample in samples.iter().flatten() {
            assert_eq!(normalized_amplitude(*sample, peak), 0.0);
        }
    }

    #[test]
    fn over_full_scale_and_tiny_peaks_are_normalized_without_clipping() {
        for peak in [2.0, f32::MIN_POSITIVE / 2.0] {
            let samples = [[-peak, peak / 2.0], [peak, f32::NAN]];
            let measured = display_peak(&samples);
            assert_eq!(normalized_amplitude(-peak, measured), -1.0);
            assert_eq!(normalized_amplitude(peak / 2.0, measured), 0.5);
            assert_eq!(normalized_amplitude(f32::NAN, measured), 0.0);
        }
    }
}
