pub const BG_APP: u32 = 0x16171A;
pub const BG_SIDEBAR: u32 = 0x1B1D22;
pub const BG_TOOLBAR: u32 = 0x1E2026;
pub const BG_CARD: u32 = 0x22252C;
pub const BG_CARD_HOVER: u32 = 0x292D36;
pub const BG_INPUT: u32 = 0x14161A;
pub const BG_SELECTED: u32 = 0x263B5E;
pub const BG_CHIP: u32 = 0x282C35;
pub const BG_CHIP_HOVER: u32 = 0x333845;

pub const BORDER: u32 = 0x2E323D;
pub const BORDER_ACTIVE: u32 = 0x4C8BF5;
pub const BORDER_SUBTLE: u32 = 0x252932;

pub const TEXT_PRIMARY: u32 = 0xECEDF0;
pub const TEXT_SECONDARY: u32 = 0x9AA0AE;
pub const TEXT_MUTED: u32 = 0x6B7280;

pub const ACCENT: u32 = 0x4C8BF5;
pub const ACCENT_HOVER: u32 = 0x5D97F7;
pub const STAR_ACTIVE: u32 = 0xF5B731;
pub const DANGER: u32 = 0xE05A5A;
pub const DANGER_BG: u32 = 0x3B1F22;

pub const PRESET_COLORS: &[(&str, (u8, u8, u8))] = &[
    ("赤", (229, 72, 77)),
    ("橙", (245, 130, 49)),
    ("黄", (245, 200, 66)),
    ("緑", (58, 178, 108)),
    ("青緑", (43, 178, 185)),
    ("青", (59, 130, 246)),
    ("藍", (99, 102, 241)),
    ("紫", (168, 85, 247)),
    ("桃", (236, 72, 153)),
    ("白", (235, 238, 242)),
    ("灰黒", (56, 62, 72)),
];

pub fn rgb_to_hex_u32(c: (u8, u8, u8)) -> u32 {
    ((c.0 as u32) << 16) | ((c.1 as u32) << 8) | (c.2 as u32)
}
