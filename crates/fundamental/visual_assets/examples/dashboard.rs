fn main() {
    let output = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "visual_assets_demo.html".to_owned());
    let html = visual_assets::demo_page();
    std::fs::write(&output, html).expect("write demo page");
    println!("wrote {output}");
}
