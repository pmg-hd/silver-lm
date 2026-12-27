//! Hand picked colours of skin, hair, eyes and clothes.

use super::Paint;

const fn p(code: u32) -> Paint {
    Paint::hex(code)
}

/// From very fair to very dark.
pub const SKIN: [Paint; 9] = [
    p(0xfff0e6),
    p(0xffe5d6),
    p(0xfbd8c2),
    p(0xf3c6a6),
    p(0xe2ae8c),
    p(0xc69375),
    p(0xa57558),
    p(0x845742),
    p(0x613f30),
];

pub struct Hair {
    pub root: Paint,
    pub tip: Paint,
    pub weight: f32,
    /// How well it goes with dark skin: 0 fair only .. 1 any.
    pub dark_skin: f32,
}

const fn hair(root: u32, tip: u32, weight: f32, dark_skin: f32) -> Hair {
    Hair {
        root: p(root),
        tip: p(tip),
        weight,
        dark_skin,
    }
}

pub const NATURAL_HAIR: [Hair; 11] = [
    hair(0x262632, 0x41425a, 1.4, 1.0),
    hair(0x2e2523, 0x4d3e3a, 1.4, 1.0),
    hair(0x432d25, 0x6b4a3a, 1.6, 1.0),
    hair(0x613c2a, 0x92603f, 1.5, 0.7),
    hair(0x85603f, 0xb48e60, 1.1, 0.3),
    hair(0xb6874b, 0xe0b878, 0.9, 0.2),
    hair(0xdcb877, 0xf5dfa6, 0.9, 0.2),
    hair(0xcbb99a, 0xe8d9c2, 0.4, 0.1),
    hair(0x7e3626, 0xb25a39, 0.7, 0.5),
    hair(0xc4642f, 0xe89853, 0.6, 0.1),
    hair(0x52353a, 0x7f5254, 0.5, 0.8),
];

pub const ANIME_HAIR: [Hair; 15] = [
    hair(0x7facd6, 0xb9dff4, 1.0, 0.6),
    hair(0x35508e, 0x6488c8, 1.2, 0.9),
    hair(0x3f8f90, 0x82cabf, 1.0, 0.9),
    hair(0x5a8c5c, 0x9cc78c, 0.9, 0.7),
    hair(0x92c9ae, 0xc9eed9, 0.6, 0.6),
    hair(0xe096ad, 0xf8c9d2, 1.1, 0.6),
    hair(0xc05e7b, 0xe898a7, 0.9, 0.8),
    hair(0x7a5fa9, 0xac93d6, 1.1, 0.9),
    hair(0xb3a1d5, 0xdfd2f1, 0.6, 0.6),
    hair(0xb2b5c2, 0xdadde6, 0.5, 0.9),
    hair(0x6e2d45, 0xa24e66, 1.0, 1.0),
    hair(0x3b3054, 0x645384, 1.1, 1.0),
    hair(0xd9775f, 0xf3ae8b, 0.7, 0.6),
    hair(0x2e4a55, 0x55808a, 0.9, 1.0),
    hair(0xe7dfd3, 0xf6f1ea, 0.4, 0.9),
];

/// Grey, silver and white, for hair that lost its colour.
pub const GREY: [Paint; 4] = [p(0x8d8b8c), p(0xaaa9ad), p(0xc6c5c8), p(0xe4e1dd)];

pub const NATURAL_IRIS: [(Paint, f32); 9] = [
    (p(0x6d4430), 2.0),
    (p(0x8a5a36), 1.8),
    (p(0xa87a3e), 1.0),
    (p(0x8b8446), 0.8),
    (p(0x5c8f5a), 1.0),
    (p(0x4f7fb5), 1.3),
    (p(0x6fa5cf), 1.0),
    (p(0x7f8c9c), 0.8),
    (p(0x4a3532), 1.0),
];

pub const ANIME_IRIS: [(Paint, f32); 9] = [
    (p(0x7a56b8), 1.0),
    (p(0xa877d0), 0.7),
    (p(0xd06a90), 0.8),
    (p(0xb84552), 0.7),
    (p(0xe0a02e), 1.1),
    (p(0x2fa39c), 1.1),
    (p(0x46b27a), 1.0),
    (p(0x3a63c4), 1.1),
    (p(0xdd7a3a), 0.6),
];

pub const LEATHER: [Paint; 6] = [
    p(0x7a5236),
    p(0x5b3d2c),
    p(0x94663f),
    p(0x43332d),
    p(0x6d3f35),
    p(0xa98058),
];

/// Gold, brass, silver, copper.
pub const METAL: [Paint; 4] = [p(0xe3bd68), p(0xc69a4e), p(0xd4d8de), p(0xc9825a)];

/// Colours that go together. `light` suits shirts, `deep` trousers and shoes.
pub struct Harmony {
    pub name: &'static str,
    pub hero: Paint,
    pub mate: Paint,
    pub light: Paint,
    pub deep: Paint,
    pub trim: Paint,
}

const fn harmony(
    name: &'static str,
    hero: u32,
    mate: u32,
    light: u32,
    deep: u32,
    trim: u32,
) -> Harmony {
    Harmony {
        name,
        hero: p(hero),
        mate: p(mate),
        light: p(light),
        deep: p(deep),
        trim: p(trim),
    }
}

pub const CLOTHES: [Harmony; 20] = [
    harmony("canal", 0x7aa9cf, 0x3f6690, 0xf3ecdd, 0x34435f, 0xd9ab5a),
    harmony("canal", 0x9cc4dc, 0xc98a63, 0xf5efe3, 0x4d5a6e, 0x3f6690),
    harmony("lagoon", 0x5fa39a, 0x2f6a6c, 0xeef0e2, 0x374a52, 0xe0b46a),
    harmony("lagoon", 0x86bfae, 0xe2c188, 0xf4efe0, 0x4b5f5c, 0xc4694c),
    harmony("saffron", 0xd9a648, 0x8c5a3a, 0xf6ecd6, 0x5a4436, 0x3f7a86),
    harmony("saffron", 0xe3bf72, 0x5c84a6, 0xf7f0e1, 0x43506a, 0xb75c43),
    harmony(
        "terracotta",
        0xc4694c,
        0x8a4438,
        0xf3e6d3,
        0x4e3a38,
        0xe0b46a,
    ),
    harmony(
        "terracotta",
        0xd28a6a,
        0x4f7f80,
        0xf6ebdc,
        0x55494b,
        0xf0d9a8,
    ),
    harmony("marble", 0xe9dfca, 0x9db0bd, 0xfaf5ea, 0x6a6f7c, 0xc99a4b),
    harmony("marble", 0xd9cdb8, 0x7d95a8, 0xf4eee2, 0x565261, 0x8a5a78),
    harmony("plum", 0x7d5078, 0x4c3a5c, 0xefe4e0, 0x3b3448, 0xd8b06c),
    harmony("plum", 0xa67a9c, 0x5f6f98, 0xf4ebe8, 0x4a4259, 0xe8cf9a),
    harmony("navy", 0x3a5078, 0x8fb0cb, 0xf0ebdf, 0x2f3850, 0xcf9c55),
    harmony("navy", 0x465c86, 0xb5533f, 0xf1e9da, 0x383a4a, 0xf0e2bd),
    harmony("olive", 0x8a9560, 0x5d6b48, 0xf1ead3, 0x4c4a3c, 0xc9784a),
    harmony("olive", 0xa7ad7c, 0x94614a, 0xf4eddb, 0x54503f, 0x4a7a84),
    harmony("rope", 0xb99a72, 0x4a6580, 0xefe4cd, 0x4a4240, 0x7f3f3a),
    harmony("rope", 0x9b8064, 0x6d8d90, 0xeadfc9, 0x3e3f48, 0xdba953),
    harmony("wine", 0x934353, 0x5b3142, 0xf2e5da, 0x40333c, 0xdcb274),
    harmony("wine", 0xb9707a, 0x6b7f9c, 0xf6ebe4, 0x4b434f, 0xf0dcae),
];
