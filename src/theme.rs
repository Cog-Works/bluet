use gpui::{Background, Hsla, linear_color_stop, linear_gradient, rgb};

pub(crate) const GUTTER: f32 = 36.0;
pub(crate) const INSPECTOR: f32 = 348.0;

pub struct C;

impl C {
    pub fn bg() -> Hsla {
        rgb(0x101115).into()
    }
    /// Cool top-edge reflection over a dark translucent base. Keep text
    /// legible even on bright desktops without compositor blur.
    pub fn glass() -> Background {
        linear_gradient(
            155.0,
            linear_color_stop(Hsla::from(rgb(0x20293a)).opacity(0.89), 0.),
            linear_color_stop(Hsla::from(rgb(0x13151e)).opacity(0.94), 1.),
        )
    }
    // Overlays sit above other text, so they need a denser tint.
    pub fn overlay() -> Background {
        linear_gradient(
            155.0,
            linear_color_stop(Hsla::from(rgb(0x222c40)).opacity(0.97), 0.),
            linear_color_stop(Hsla::from(rgb(0x171921)).opacity(0.99), 1.),
        )
    }
    pub fn frost() -> Background {
        linear_gradient(
            160.0,
            linear_color_stop(Hsla::from(rgb(0x2e4165)).opacity(0.42), 0.),
            linear_color_stop(Hsla::from(rgb(0x171921)).opacity(0.94), 0.64),
        )
    }
    pub fn rim() -> Hsla {
        let ice: Hsla = rgb(0xb1cfff).into();
        ice.opacity(0.22)
    }
    pub fn sidebar() -> Hsla {
        rgb(0x17181e).into()
    }
    pub fn panel() -> Hsla {
        rgb(0x1b1c23).into()
    }
    pub fn raised() -> Hsla {
        rgb(0x24262e).into()
    }
    pub fn raised_hover() -> Hsla {
        rgb(0x272930).into()
    }
    pub fn border() -> Hsla {
        rgb(0x303139).into()
    }
    pub fn fg() -> Hsla {
        rgb(0xf4f4f7).into()
    }
    pub fn muted() -> Hsla {
        rgb(0xb6b7c2).into()
    }
    pub fn subtle() -> Hsla {
        rgb(0x9496a5).into()
    }
    pub fn accent() -> Hsla {
        rgb(0x8ab7ff).into()
    }
    pub fn primary_hover() -> Hsla {
        rgb(0xa1c7ff).into()
    }
    pub fn selection() -> Hsla {
        rgb(0x253447).into()
    }
    pub fn selection_hover() -> Hsla {
        rgb(0x2e4058).into()
    }
    pub fn green() -> Hsla {
        rgb(0x76d7b6).into()
    }
    pub fn green_bg() -> Hsla {
        rgb(0x1c342e).into()
    }
    pub fn red() -> Hsla {
        rgb(0xff8b86).into()
    }
    pub fn error_bg() -> Hsla {
        rgb(0x3d252b).into()
    }
    pub fn error_border() -> Hsla {
        rgb(0x774044).into()
    }
    pub fn forget_bg() -> Hsla {
        rgb(0x933d44).into()
    }
    pub fn toggle_off() -> Hsla {
        rgb(0x43454f).into()
    }
    pub fn blue() -> Hsla {
        rgb(0x809df8).into()
    }
    pub fn lavender() -> Hsla {
        rgb(0xb8a4ff).into()
    }
    pub fn cyan() -> Hsla {
        rgb(0x73d5ff).into()
    }
    pub fn dialog_backdrop() -> Hsla {
        let color: Hsla = rgb(0x06080D).into();
        color.opacity(0.72)
    }
    pub fn prompt_backdrop() -> Hsla {
        let color: Hsla = rgb(0x06080D).into();
        color.opacity(0.91)
    }
    pub fn shadow(alpha: f32) -> Hsla {
        gpui::black().opacity(alpha)
    }
}
