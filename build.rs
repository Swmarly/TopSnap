use std::{env, fs, io, path::PathBuf};

const SIZE: usize = 32;
const STROKES: [((f32, f32), (f32, f32)); 4] = [
    ((8.0, 8.0), (24.0, 8.0)),
    ((16.0, 24.0), (16.0, 13.0)),
    ((11.0, 18.0), (16.0, 13.0)),
    ((16.0, 13.0), (21.0, 18.0)),
];

fn on_stroke(point: (f32, f32), start: (f32, f32), end: (f32, f32)) -> bool {
    let width = end.0 - start.0;
    let height = end.1 - start.1;
    let offset_x = point.0 - start.0;
    let offset_y = point.1 - start.1;
    let position = ((offset_x * width + offset_y * height) / (width * width + height * height))
        .clamp(0.0, 1.0);
    (offset_x - position * width).powi(2) + (offset_y - position * height).powi(2)
        <= 1.25_f32.powi(2)
}

fn pixel(column: usize, row: usize, size: usize, tile: [u32; 3]) -> [u8; 4] {
    let scale = SIZE as f32 / size as f32;
    let mut fill = 0;
    let mut ink = 0;
    for sample in 0..16 {
        let horizontal = (column as f32 + (sample % 4) as f32 * 0.25 + 0.125) * scale;
        let vertical = (row as f32 + (sample / 4) as f32 * 0.25 + 0.125) * scale;
        let corner_x = (horizontal - 16.0).abs().max(8.0) - 8.0;
        let corner_y = (vertical - 16.0).abs().max(8.0) - 8.0;
        if corner_x * corner_x + corner_y * corner_y <= 49.0 {
            if STROKES
                .iter()
                .any(|&(start, end)| on_stroke((horizontal, vertical), start, end))
            {
                ink += 1;
            } else {
                fill += 1;
            }
        }
    }
    let [red, green, blue] = tile.map(|channel| ((channel * fill + 255 * ink + 8) / 16) as u8);
    let alpha = ((255 * (fill + ink) + 8) / 16) as u8;
    [blue, green, red, alpha]
}

fn icon_bitmap(size: usize, tile: [u32; 3]) -> Vec<u8> {
    let mut bitmap = Vec::new();
    bitmap.extend(40u32.to_le_bytes());
    bitmap.extend((size as u32).to_le_bytes());
    bitmap.extend((2 * size as u32).to_le_bytes());
    bitmap.extend(1u16.to_le_bytes());
    bitmap.extend(32u16.to_le_bytes());
    bitmap.extend([0; 24]);
    let mask_stride = size.div_ceil(32) * 4;
    let mut mask = vec![0u8; mask_stride * size];
    for row in (0..size).rev() {
        for column in 0..size {
            let color = pixel(column, row, size, tile);
            bitmap.extend(color);
            if color[3] == 0 {
                mask[(size - 1 - row) * mask_stride + column / 8] |= 0x80 >> (column % 8);
            }
        }
    }
    bitmap.extend(mask);
    bitmap
}

fn resource(output: &mut Vec<u8>, kind: u16, id: u16, data: &[u8]) {
    output.extend((data.len() as u32).to_le_bytes());
    output.extend(32u32.to_le_bytes());
    for word in [u16::MAX, kind, u16::MAX, id] {
        output.extend(word.to_le_bytes());
    }
    output.extend([0; 16]);
    output.extend(data);
    output.resize((output.len() + 3) & !3, 0);
}

fn main() -> io::Result<()> {
    println!("cargo:rerun-if-changed=build.rs");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows")
        || env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc")
    {
        return Ok(());
    }

    const RT_ICON: u16 = 3;
    const RT_GROUP_ICON: u16 = 14;
    let mut output = Vec::new();
    resource(&mut output, 0, 0, &[]);
    for (id, size, tile) in [(1u16, SIZE, [8, 117, 205]), (2, 16, [99, 106, 115])] {
        let bitmap = icon_bitmap(size, tile);
        let mut group = vec![0, 0, 1, 0, 1, 0, size as u8, size as u8, 0, 0, 1, 0, 32, 0];
        group.extend((bitmap.len() as u32).to_le_bytes());
        group.extend(id.to_le_bytes());
        resource(&mut output, RT_ICON, id, &bitmap);
        resource(&mut output, RT_GROUP_ICON, id, &group);
    }

    if env::var_os("CARGO_FEATURE_SETUP_WRAPPER").is_some() {
        const RT_MANIFEST: u16 = 24;
        resource(
            &mut output,
            RT_MANIFEST,
            1,
            br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="requireAdministrator" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
</assembly>"#,
        );
        println!("cargo:rustc-link-arg-bin=topsnap-setup=/MANIFEST:NO");
    }

    let path = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("topsnap.res");
    fs::write(&path, output)?;
    let binary = if env::var_os("CARGO_FEATURE_SETUP_WRAPPER").is_some() {
        "topsnap-setup"
    } else {
        "topsnap"
    };
    println!("cargo:rustc-link-arg-bin={binary}={}", path.display());
    Ok(())
}
