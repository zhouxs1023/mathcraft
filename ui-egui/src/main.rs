mod app;
mod latex;
mod mathdoc;
mod mathedit;
mod plot;
mod render;
mod session;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1180.0, 780.0])
            .with_min_inner_size([900.0, 600.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Mathcraft Worksheet (egui)",
        options,
        Box::new(|cc| Ok(Box::new(app::WorksheetApp::new(&cc.egui_ctx)))),
    )
}
