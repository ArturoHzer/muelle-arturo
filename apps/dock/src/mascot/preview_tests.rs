//! Explicit export of the actual renderer, keeping Settings previews in sync.
use super::*;

const CHARACTERS: [(&str, Character); 7] = [
    ("crab", Character::Crab),
    ("cat", Character::Cat),
    ("fox", Character::Fox),
    ("capybara", Character::Capybara),
    ("mochi", Character::Mochi),
    ("girl", Character::Girl),
    ("santa", Character::Santa),
];

#[test]
#[ignore = "Explicitly regenerates Settings sprites and a local contact sheet, without windows or input"]
fn export_settings_mascot_previews() -> Result<()> {
    use std::{collections::BTreeMap, fmt::Write};
    let output = std::env::var_os("MUELLE_MASCOT_EXPORT")
        .ok_or_else(|| anyhow::anyhow!("set MUELLE_MASCOT_EXPORT to an output folder"))?;
    let output = std::path::PathBuf::from(output);
    std::fs::create_dir_all(&output)?;
    let mut palette = Vec::<[u8; 3]>::new();
    let alphabet = b"abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
    let mut sprites = BTreeMap::new();
    for (name, character) in CHARACTERS {
        let image = pose_image(character, Face::Happy, false, 1);
        let mut rows = Vec::new();
        for row in image.bgra.chunks_exact(image.width as usize * 4) {
            let mut encoded = String::new();
            for cell in row.as_chunks::<4>().0 {
                if cell[3] == 0 {
                    encoded.push('.');
                    continue;
                }
                let rgb = [cell[2], cell[1], cell[0]];
                let index = match palette.iter().position(|p| *p == rgb) {
                    Some(i) => i,
                    None => {
                        palette.push(rgb);
                        palette.len() - 1
                    }
                };
                encoded.push(char::from(
                    *alphabet
                        .get(index)
                        .ok_or_else(|| anyhow::anyhow!("preview palette too large"))?,
                ));
            }
            rows.push(encoded);
        }
        sprites.insert(name, rows);
    }
    let mut source = String::from(
        "// Generated from the dock's own sprites (apps/dock/src/mascot.rs).\n// Regenerate with mascot::preview_tests::export_settings_mascot_previews.\nexport const MASCOT_PALETTE: Readonly<Record<string, string>> = {\n",
    );
    for (i, [r, g, b]) in palette.iter().enumerate() {
        writeln!(
            source,
            "  {}: \"#{r:02x}{g:02x}{b:02x}\",",
            char::from(alphabet[i])
        )?;
    }
    source.push_str("};\n\nexport const MASCOT_SPRITES = {\n");
    for (name, _) in CHARACTERS {
        writeln!(source, "  {name}: [")?;
        for row in &sprites[name] {
            writeln!(source, "    \"{row}\",")?;
        }
        source.push_str("  ],\n");
    }
    source.push_str("} as const;\n");
    std::fs::write(output.join("mascots.ts"), source)?;
    // Contact sheet: five expressions × two stepping poses from the renderer.
    let (tile_w, tile_h) = (26 * 8, 29 * 8);
    let (width, height) = (tile_w * 5, tile_h * 2);
    let mut rgba = vec![0u8; (width * height * 4) as usize];
    for (i, face) in Face::ALL.into_iter().enumerate() {
        for (j, step) in [false, true].into_iter().enumerate() {
            let image = pose_image(Character::Santa, face, step, 8);
            for y in 0..image.height {
                for x in 0..image.width {
                    let from = ((y * image.width + x) * 4) as usize;
                    let to =
                        (((y + j as u32 * tile_h) * width + x + i as u32 * tile_w) * 4) as usize;
                    let p = &image.bgra[from..from + 4];
                    rgba[to..to + 4].copy_from_slice(&[p[2], p[1], p[0], p[3]]);
                }
            }
        }
    }
    let mut encoder = png::Encoder::new(
        std::fs::File::create(output.join("santa-poses.png"))?,
        width,
        height,
    );
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&rgba)?;
    Ok(())
}
