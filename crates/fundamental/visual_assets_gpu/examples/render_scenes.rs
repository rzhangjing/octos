use visual_assets::ThemeId;
use visual_assets_gpu::{PREVIEW_HEIGHT, PREVIEW_WIDTH, SceneId, ScenePalette, SceneRenderer};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let output = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "visual_assets_scenes".to_owned());
    std::fs::create_dir_all(&output)?;
    let theme = ThemeId::CampusJade.theme();
    let palette = ScenePalette::from_theme(theme);
    let renderer = SceneRenderer::new()?;
    for scene in SceneId::ALL {
        let png = renderer.render_png(scene, palette, PREVIEW_WIDTH, PREVIEW_HEIGHT)?;
        let path = std::path::Path::new(&output).join(format!("{}.png", scene.id()));
        std::fs::write(&path, png)?;
        println!("wrote {}", path.display());
    }
    Ok(())
}
