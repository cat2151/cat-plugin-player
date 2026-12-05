//! Headless test frames: egui panics when a frame's texture changes are dropped unapplied.
use eframe::egui;

/// The frame's output with its texture changes discarded; a headless test has no renderer.
pub(crate) fn headless(mut output: egui::FullOutput) -> egui::FullOutput {
    output.textures_delta.clear();
    output
}
