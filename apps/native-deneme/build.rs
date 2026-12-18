// Arayüz ayrı .slint dosyasında; fontlar ve logo derlemede ikilinin içine gömülüyo.
fn main() {
    slint_build::compile_with_config(
        "ui/ana.slint",
        slint_build::CompilerConfiguration::new().with_style("fluent-dark".into()),
    )
    .unwrap();
}
