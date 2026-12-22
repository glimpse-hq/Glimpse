//! The app's colors (App.css) as the live view uses them.

use crate::native_ui::canvas::Color;

pub struct Theme {
    pub background: Color,
    pub floating: Color,
    pub elevated: Color,
    pub border: Color,
    pub border_strong: Color,
    pub border_hover: Color,
    pub text: Color,
    pub secondary: Color,
    pub muted: Color,
    pub disabled: Color,
    pub accent: Color,
    pub success: Color,
    /// Behind a hovered button.
    pub hover: Color,
    pub thumb: Color,
    pub thumb_hover: Color,
    pub selection: Color,
    /// `--shadow-lg`: drop, blur and color of its two layers.
    pub shadow: [(f32, f32, Color); 2],
    /// `--shadow-sm`'s drop.
    pub shadow_small: Color,
}

const BLACK: Color = Color::hex(0x000000);
const WHITE: Color = Color::hex(0xffffff);
const INK: Color = Color::hex(0x1a1716);
pub const RECORDING: Color = Color::hex(0xff3b30);
pub const ON_RECORDING: Color = WHITE;
pub const THUMB: Color = WHITE;

pub static DARK: Theme = Theme {
    background: Color::hex(0x0a0a0c),
    floating: Color::hex(0x161618),
    elevated: Color::hex(0x1a1a22),
    border: Color::hex(0x1f1f28),
    border_strong: Color::hex(0x2a2a32),
    border_hover: Color::hex(0x3a3a45),
    text: Color::hex(0xe8e8eb),
    secondary: Color::hex(0xa0a0ab),
    muted: Color::hex(0x85858f),
    disabled: Color::hex(0x4a4a54),
    accent: Color::hex(0xfbbf24),
    success: Color::hex(0x10b981),
    hover: WHITE.alpha(0.04),
    thumb: WHITE.alpha(0.1),
    thumb_hover: WHITE.alpha(0.2),
    selection: Color::hex(0xfbbf24).alpha(0.3),
    shadow: [
        (12.0, 28.0, BLACK.alpha(0.46)),
        (3.0, 6.0, BLACK.alpha(0.3)),
    ],
    shadow_small: BLACK.alpha(0.28),
};

pub static LIGHT: Theme = Theme {
    background: Color::hex(0xfaf9f7),
    floating: WHITE,
    elevated: Color::hex(0xe3e0da),
    border: Color::hex(0xeae7e2),
    border_strong: Color::hex(0xd5d1ca),
    border_hover: Color::hex(0x8a867e),
    text: INK,
    secondary: Color::hex(0x423e39),
    muted: Color::hex(0x66625b),
    disabled: Color::hex(0x938e86),
    accent: Color::hex(0xe5a019),
    success: Color::hex(0x047857),
    hover: INK.alpha(0.05),
    thumb: INK.alpha(0.18),
    thumb_hover: INK.alpha(0.32),
    selection: Color::hex(0xe5a019).alpha(0.3),
    shadow: [(12.0, 28.0, INK.alpha(0.14)), (3.0, 6.0, INK.alpha(0.08))],
    shadow_small: INK.alpha(0.06),
};
