//! The look: colours, type and fonts, and Rune's controls drawn in them. The values are the design system's
//! `tokens/tokens.css` (as of 2026-12-01) with the `phosphor` accent: change them there first.

use rune::{Color, Shadow, TextStyle};
use rune_kit::{Kit, Radius};

/// JetBrains Mono, the interface's font. Rune brings Inter, the content's.
pub const FONTS: &[&[u8]] = &[
    include_bytes!("../fonts/JetBrainsMono_400Regular.ttf"),
    include_bytes!("../fonts/JetBrainsMono_500Medium.ttf"),
    include_bytes!("../fonts/JetBrainsMono_600SemiBold.ttf"),
];
pub const FAMILIES: (&str, &str) = ("Inter", "JetBrains Mono");

// The type roles.
pub const TITLE: TextStyle = TextStyle::new(17.0, 600.0).mono().lh(23.0);
pub const BOOT: TextStyle = TextStyle::new(20.0, 600.0).mono().lh(24.0).tracking(-0.2);
pub const LABEL: TextStyle = TextStyle::new(11.0, 500.0).mono().lh(13.0).tracking(1.32);
pub const TAG: TextStyle = TextStyle::new(11.0, 500.0).mono().lh(11.0).tracking(0.66);
pub const CONTROL: TextStyle = TextStyle::new(13.0, 500.0).mono().lh(16.0);
pub const CODE: TextStyle = TextStyle::new(13.0, 400.0).mono().lh(16.0);
pub const META: TextStyle = TextStyle::new(12.0, 400.0).mono().lh(16.0).features("'tnum' 1");
pub const ROW: TextStyle = TextStyle::new(14.0, 400.0).lh(19.0);
pub const ROW_UNREAD: TextStyle = TextStyle::new(14.0, 600.0).lh(19.0);
pub const TEXT: TextStyle = TextStyle::new(13.0, 400.0).lh(17.5);

/// What every component draws with.
pub struct Look {
    pub t: Tokens,
    pub k: Kit,
    /// The same with fields in mono, for names, addresses and keys.
    pub code: Kit,
}

impl Look {
    pub fn new(dark: bool) -> Self {
        let t = Tokens::new(dark);
        let k = t.kit(dark);
        let mut code = k.clone();
        code.ty.ui_compact = CODE;
        Self { t, k, code }
    }
}

#[derive(Clone, Copy)]
pub struct Tokens {
    pub side: Color,
    pub bg: Color,
    pub panel: Color,
    pub hover: Color,
    pub selection: Color,
    pub line: Color,
    pub line_strong: Color,
    pub subtle: Color,
    pub muted: Color,
    pub fg: Color,
    pub on_accent: Color,
    pub accent: Color,
    pub accent_strong: Color,
    pub accent_soft: Color,
    pub danger: Color,
    pub warning: Color,
}

impl Tokens {
    pub fn new(dark: bool) -> Self {
        let pick = |light: u32, night: u32| Color::srgb(if dark { night } else { light });
        Self {
            side: pick(0xeceef5, 0x070812),
            bg: pick(0xf5f6fb, 0x0b0d19),
            panel: pick(0xffffff, 0x131624),
            hover: pick(0xe5e7f0, 0x1a1d2c),
            selection: pick(0xd7f4dc, 0x212538),
            line: pick(0xd7dae6, 0x2a2f45),
            line_strong: pick(0xc3c7d5, 0x3c4158),
            subtle: pick(0x727995, 0x727995),
            muted: pick(0x51576f, 0xb0c0d1),
            fg: pick(0x0b0d19, 0xdaf6fb),
            on_accent: pick(0xffffff, 0x04050b),
            accent: pick(0x007835, 0x00fd77),
            accent_strong: pick(0x00642b, 0x9dffb2),
            accent_soft: pick(0xd7f4dc, 0x0d371a),
            danger: pick(0xa60018, 0xff8281),
            warning: pick(0x774a02, 0xffc845),
        }
    }

    /// Rune's controls in these colours: flat fills, 1px `line-strong` edges, small radii and mono labels.
    pub fn kit(&self, dark: bool) -> Kit {
        let mut k = Kit::neutral(dark);
        let edge = vec![Shadow {
            spread: 1.0,
            color: self.line_strong,
            ..Shadow::default()
        }];
        let c = &mut k.c;
        (c.page, c.bg_base, c.bg_deep) = (self.bg, self.bg, self.side);
        (c.layer_01, c.layer_02, c.layer_03, c.layer_04) = (self.panel, self.hover, self.line_strong, self.line_strong);
        c.bg_button_neutral = self.panel;
        c.bg_accent = self.accent;
        // The primary button: a flat accent fill.
        c.bg_icon_button_contrast = self.accent;
        (c.submit_highlight, c.submit_hover) = (Color::TRANSPARENT, self.accent_strong.alpha(0.6));
        (c.submit_fg, c.submit_icon) = (self.on_accent, self.on_accent);
        (c.text_base, c.text_muted, c.text_faint, c.text_accent) = (self.fg, self.muted, self.muted, self.accent);
        (c.icon_base, c.icon_muted, c.icon_faint, c.icon_accent) = (self.fg, self.muted, self.muted, self.accent);
        (c.border_weak, c.border_muted) = (self.line, self.line_strong);
        (c.border_base, c.border_strong) = (self.line_strong, self.line_strong);
        (c.border_focus, c.hover, c.pressed) = (self.accent, self.hover, self.selection);
        (c.knob, c.knob_on) = (self.fg, self.on_accent);
        c.danger.fg = self.danger;
        let e = &mut k.elevation;
        (e.raised, e.button_neutral, e.elements) = (edge.clone(), edge.clone(), edge.clone());
        (e.button_contrast, e.knob) = (vec![], vec![]);
        e.floating = edge;
        (k.ty.ui, k.ty.ui_medium) = (CONTROL, CONTROL);
        // Fields hold what people write.
        k.ty.ui_compact = ROW;
        (k.ty.small, k.ty.small_medium) = (META, META);
        k.radius = Radius {
            xs: 1.0,
            sm: 2.0,
            md: 3.0,
            lg: 4.0,
            xl: 6.0,
        };
        k
    }
}
