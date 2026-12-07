use eframe::egui;

pub(crate) fn button() -> egui::Button<'static> {
    egui::Button::new(egui::Atom::paint(egui::vec2(12.0, 12.0), |ui, args| {
        let center = args.rect.center();
        let stroke = egui::Stroke::new(1.5, args.fallback_text_color);
        let lines = [-4.0, 0.0, 4.0].map(|dy| {
            egui::Shape::line_segment(
                [center + egui::vec2(-6.0, dy), center + egui::vec2(6.0, dy)],
                stroke,
            )
        });
        ui.painter().add(egui::Shape::Vec(lines.into()));
    }))
}

#[cfg(test)]
pub(crate) fn painted_center(output: &egui::FullOutput) -> egui::Pos2 {
    output
        .shapes
        .iter()
        .find_map(|clipped| {
            let egui::Shape::Vec(lines) = &clipped.shape else {
                return None;
            };
            let [top, middle, bottom] = lines.as_slice() else {
                return None;
            };
            let egui::Shape::LineSegment { points, .. } = middle else {
                return None;
            };
            let center = points[0].lerp(points[1], 0.5);
            [top, middle, bottom]
                .into_iter()
                .zip([-4.0, 0.0, 4.0])
                .all(|(shape, dy)| {
                    matches!(shape, egui::Shape::LineSegment { points, stroke }
                        if stroke.width > 0.0 && stroke.color != egui::Color32::TRANSPARENT
                            && *points == [center + egui::vec2(-6.0, dy), center + egui::vec2(6.0, dy)])
                })
                .then_some(center)
        })
        .expect("three visible horizontal lines in the hamburger button")
}
