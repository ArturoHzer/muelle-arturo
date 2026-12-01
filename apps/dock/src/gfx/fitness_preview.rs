//! Export the production sprite, lift geometry and Direct2D weight painter.
use super::*;
use crate::mascot::{self, Character, Face, workout};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_CPU_READ, D2D1_BITMAP_OPTIONS_TARGET,
    D2D1_DEVICE_CONTEXT_OPTIONS_NONE, D2D1_MAP_OPTIONS_READ,
};

fn frame(dc: &ID2D1DeviceContext, character: Character, t: f32, x: f32, y: f32) -> Result<()> {
    let faces = [Face::Neutral, Face::Sleep, Face::Happy];
    let image = mascot::workout_image(character, Face::Neutral, 3);
    let (w, h) = (image.width as f32, image.height as f32);
    let rig = workout::Rig::new(character, (w, h), 144.0);
    let p = rig.pose(t);
    let image = mascot::workout_image(character, faces[p.face], 3);
    let x = x + (144.0 - w) / 2.0;
    let y = y + 116.0 - h;
    unsafe {
        dc.SetTransform(&Matrix3x2::translation(x, y));
    }
    draw_image_in(
        dc,
        &image,
        D2D_RECT_F {
            left: 0.0,
            top: p.body_y,
            right: w,
            bottom: p.body_y + h * p.body_scale,
        },
        D2D1_INTERPOLATION_MODE_NEAREST_NEIGHBOR,
    )?;
    let thickness = rig.thickness;
    let color = workout::hand_color(character);
    let fill = unsafe {
        dc.CreateSolidColorBrush(
            &rgb(
                f32::from(color.R) / 255.0,
                f32::from(color.G) / 255.0,
                f32::from(color.B) / 255.0,
                p.alpha,
            ),
            None,
        )?
    };
    let edge = unsafe {
        dc.CreateSolidColorBrush(
            &rgb(63.0 / 255.0, 38.0 / 255.0, 35.0 / 255.0, p.alpha * 0.86),
            None,
        )?
    };
    for i in 0..4 {
        let (a, angle, scale) = rig.limb(p, i);
        let angle = angle.to_radians();
        let b = Vector2::new(
            a.X - angle.sin() * scale * 10.0,
            a.Y + angle.cos() * scale * 10.0,
        );
        let a = Vector2::new(a.X, a.Y);
        for (brush, width) in [(&edge, thickness * 1.4), (&fill, thickness)] {
            unsafe {
                dc.DrawLine(a, b, brush, width, None);
                for point in [a, b] {
                    dc.FillEllipse(
                        &D2D1_ELLIPSE {
                            point,
                            radiusX: width / 2.0,
                            radiusY: width / 2.0,
                        },
                        brush,
                    );
                }
            }
        }
    }
    let (bw, bh) = rig.bar_size;
    let bar = rig.bar(p);
    if p.alpha > 0.0 {
        unsafe {
            dc.SetTransform(&Matrix3x2::translation(x + bar.X, y + bar.Y));
        }
        paint_barbell(dc, bw, bh)?;
    }
    unsafe {
        dc.SetTransform(&Matrix3x2::translation(x, y));
        for side in 0..2 {
            let hand = rig.hand(p, side);
            dc.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: hand.X - thickness * 0.675,
                        top: hand.Y,
                        right: hand.X + thickness * 0.675,
                        bottom: hand.Y + thickness * 1.2,
                    },
                    radiusX: thickness * 0.675,
                    radiusY: thickness * 0.675,
                },
                &fill,
            );
        }
    }
    Ok(())
}

#[test]
#[ignore = "Explicit local image export using production art; no windows, input or system changes"]
fn export_mascot_workout_frames() -> Result<()> {
    let output = std::env::var_os("MUELLE_WORKOUT_EXPORT")
        .ok_or_else(|| anyhow::anyhow!("set MUELLE_WORKOUT_EXPORT"))?;
    let output = std::path::PathBuf::from(output);
    std::fs::create_dir_all(&output)?;
    use windows::Win32::System::WinRT::{
        CreateDispatcherQueueController, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT,
        DispatcherQueueOptions,
    };
    let _queue = unsafe {
        CreateDispatcherQueueController(DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_STA,
        })?
    };
    let gfx = Gfx::new()?;
    let size = D2D_SIZE_U {
        width: 1008,
        height: 136,
    };
    let format = D2D1_PIXEL_FORMAT {
        format: DXGI_FORMAT_B8G8R8A8_UNORM,
        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
    };
    // SAFETY: Readback is confined to this test's own offscreen bitmap.
    unsafe {
        let dc = gfx
            ._d2d
            .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
        let bitmap = |flags| {
            dc.CreateBitmap(
                size,
                None,
                0,
                &D2D1_BITMAP_PROPERTIES1 {
                    pixelFormat: format,
                    dpiX: 96.0,
                    dpiY: 96.0,
                    bitmapOptions: flags,
                    ..Default::default()
                },
            )
        };
        let target = bitmap(D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW)?;
        let read = bitmap(D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW)?;
        dc.SetTarget(&target);
        let characters = [
            Character::Crab,
            Character::Cat,
            Character::Fox,
            Character::Capybara,
            Character::Mochi,
            Character::Girl,
            Character::Santa,
        ];
        for index in 0..=132 {
            dc.BeginDraw();
            dc.SetTransform(&Matrix3x2::translation(0.0, 0.0));
            dc.Clear(Some(&rgb(0.07, 0.08, 0.10, 1.0)));
            for (i, character) in characters.into_iter().enumerate() {
                frame(&dc, character, index as f32 / 132.0, i as f32 * 144.0, 0.0)?;
            }
            dc.EndDraw(None, None)?;
            read.CopyFromBitmap(None, &target, None)?;
            let map = read.Map(D2D1_MAP_OPTIONS_READ)?;
            let mut rgba = Vec::with_capacity((size.width * size.height * 4) as usize);
            for y in 0..size.height {
                let line = std::slice::from_raw_parts(
                    map.bits.add((y * map.pitch) as usize),
                    (size.width * 4) as usize,
                );
                for p in line.as_chunks::<4>().0 {
                    rgba.extend_from_slice(&[p[2], p[1], p[0], p[3]]);
                }
            }
            read.Unmap()?;
            let file = std::fs::File::create(output.join(format!("frame-{index:03}.png")))?;
            let mut encoder = png::Encoder::new(file, size.width, size.height);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.write_header()?.write_image_data(&rgba)?;
        }
    }
    Ok(())
}
