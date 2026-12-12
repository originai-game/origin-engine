use og_render::PixelScale;

#[test]
fn pixel_grid_fills_by_default_and_centres_explicit_integer_scales() {
    let grid = PixelScale {
        height: 240,
        upscale: 0,
        snap: true,
    };
    let phone = grid.fit((844, 390));
    assert_eq!((phone.width, phone.height), (519, 240));
    assert_eq!(phone.extent, (844, 390));
    assert_eq!(phone.offset, (0, 0));
    let fixed = PixelScale { upscale: 3, ..grid };
    let phone = fixed.fit((844, 390));
    assert_eq!(phone.extent, (519, 240));
    assert_eq!(phone.offset, (162, 75));
    let hd = fixed.fit((1280, 720));
    assert_eq!(hd.extent, (1278, 720));
    assert_eq!(hd.offset, (1, 0));
    assert_eq!(fixed.fit((1, 720)).extent, (1, 240));
}
