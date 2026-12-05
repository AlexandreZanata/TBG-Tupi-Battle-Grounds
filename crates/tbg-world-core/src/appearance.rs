//! The compact, validated explorer appearance recipe (ADR-0047); it never sets a gameplay value.

/// Recipe schema this build reads and writes.
pub const APPEARANCE_SCHEMA: u16 = 1;
/// Exact encoded length of a schema 1 recipe.
pub const APPEARANCE_BYTES: usize = 48;
/// Every slider runs from 0 to this value.
pub const SLIDER_MAX: u8 = 100;
/// The neutral slider position.
pub const SLIDER_NEUTRAL: u8 = 50;
pub const BODY_SLIDERS: usize = 13;
pub const FACE_SLIDERS: usize = 18;
/// Height at slider 0 and the step per slider unit (1.50 m to 2.00 m).
pub const HEIGHT_MIN_MM: u16 = 1500;
pub const HEIGHT_STEP_MM: u16 = 5;

/// Body slider names in recipe order.
pub const BODY_SLIDER_NAMES: [&str; BODY_SLIDERS] = [
    "height",
    "mass",
    "fat",
    "muscle",
    "shoulders",
    "chest",
    "belly",
    "waist",
    "hips",
    "arms",
    "legs",
    "neck",
    "leg_ratio",
];

/// Face slider names in recipe order.
pub const FACE_SLIDER_NAMES: [&str; FACE_SLIDERS] = [
    "width",
    "height",
    "jaw",
    "chin",
    "cheekbones",
    "nose_length",
    "nose_width",
    "nose_projection",
    "eye_height",
    "eye_spacing",
    "eye_opening",
    "brow_height",
    "lips",
    "mouth_width",
    "ear_size",
    "ear_shape",
    "expression",
    "age",
];

const BODY_START: usize = 4;
const FACE_START: usize = BODY_START + BODY_SLIDERS;
const FEATURES_START: usize = FACE_START + FACE_SLIDERS;

/// The body structure the frame target selects.
#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq)]
pub enum BodyFrame {
    #[default]
    Masculine,
    Feminine,
}

/// Catalog sizes a recipe's identifiers must fall under. Catalogs only append, so a recipe that
/// was valid stays valid.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AppearanceLimits {
    pub presets: u8,
    pub face_shapes: u8,
    pub skin_tones: u8,
    pub eye_colors: u8,
    pub hair_styles: u8,
    pub hair_colors: u8,
    pub beard_styles: u8,
    pub brow_styles: u8,
    pub scars: u8,
    pub paints: u8,
    pub tattoos: u8,
}

/// One explorer's look. Every field is an index or a quantized slider; nothing here is a gameplay
/// value (C011-I07, ART-002-I06).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct CharacterAppearance {
    pub frame: BodyFrame,
    pub preset: u8,
    pub body: [u8; BODY_SLIDERS],
    pub face: [u8; FACE_SLIDERS],
    pub face_shape: u8,
    pub skin_tone: u8,
    pub eye_color: u8,
    pub hair_style: u8,
    pub hair_color: u8,
    pub beard_style: u8,
    pub brow_style: u8,
    pub wrinkles: u8,
    pub freckles: u8,
    pub scar: u8,
    pub paint: u8,
    pub tattoo: u8,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AppearanceError {
    Length,
    Schema,
    Frame,
    Reserved,
    /// A slider above [`SLIDER_MAX`]; the payload is the recipe byte offset.
    Slider(u8),
    /// An identifier outside its catalog; the payload is the recipe byte offset.
    Identifier(u8),
    Hex,
}

impl Default for CharacterAppearance {
    fn default() -> Self {
        Self {
            frame: BodyFrame::Masculine,
            preset: 0,
            body: [SLIDER_NEUTRAL; BODY_SLIDERS],
            face: [SLIDER_NEUTRAL; FACE_SLIDERS],
            face_shape: 0,
            skin_tone: 0,
            eye_color: 0,
            hair_style: 0,
            hair_color: 0,
            beard_style: 0,
            brow_style: 0,
            wrinkles: 0,
            freckles: 0,
            scar: 0,
            paint: 0,
            tattoo: 0,
        }
    }
}

impl CharacterAppearance {
    /// Standing height in millimetres, from 1500 to 2000.
    pub fn height_mm(&self) -> u16 {
        HEIGHT_MIN_MM + u16::from(self.body[0].min(SLIDER_MAX)) * HEIGHT_STEP_MM
    }

    pub fn encode(&self) -> [u8; APPEARANCE_BYTES] {
        let mut bytes = [0; APPEARANCE_BYTES];
        bytes[..2].copy_from_slice(&APPEARANCE_SCHEMA.to_le_bytes());
        bytes[2] = match self.frame {
            BodyFrame::Masculine => 0,
            BodyFrame::Feminine => 1,
        };
        bytes[3] = self.preset;
        bytes[BODY_START..FACE_START].copy_from_slice(&self.body);
        bytes[FACE_START..FEATURES_START].copy_from_slice(&self.face);
        bytes[FEATURES_START..APPEARANCE_BYTES - 1].copy_from_slice(&self.features());
        bytes
    }

    /// Reads a recipe's structure; identifiers are checked by [`Self::validate`].
    pub fn decode(bytes: &[u8]) -> Result<Self, AppearanceError> {
        let bytes: &[u8; APPEARANCE_BYTES] =
            bytes.try_into().map_err(|_| AppearanceError::Length)?;
        if u16::from_le_bytes([bytes[0], bytes[1]]) != APPEARANCE_SCHEMA {
            return Err(AppearanceError::Schema);
        }
        let frame = match bytes[2] {
            0 => BodyFrame::Masculine,
            1 => BodyFrame::Feminine,
            _ => return Err(AppearanceError::Frame),
        };
        if bytes[APPEARANCE_BYTES - 1] != 0 {
            return Err(AppearanceError::Reserved);
        }
        let mut body = [0; BODY_SLIDERS];
        body.copy_from_slice(&bytes[BODY_START..FACE_START]);
        let mut face = [0; FACE_SLIDERS];
        face.copy_from_slice(&bytes[FACE_START..FEATURES_START]);
        let f = &bytes[FEATURES_START..];
        Ok(Self {
            frame,
            preset: bytes[3],
            body,
            face,
            face_shape: f[0],
            skin_tone: f[1],
            eye_color: f[2],
            hair_style: f[3],
            hair_color: f[4],
            beard_style: f[5],
            brow_style: f[6],
            wrinkles: f[7],
            freckles: f[8],
            scar: f[9],
            paint: f[10],
            tattoo: f[11],
        })
    }

    /// Decodes and validates untrusted bytes against the shipped catalog sizes.
    pub fn parse(bytes: &[u8], limits: &AppearanceLimits) -> Result<Self, AppearanceError> {
        let recipe = Self::decode(bytes)?;
        recipe.validate(limits)?;
        Ok(recipe)
    }

    pub fn validate(&self, limits: &AppearanceLimits) -> Result<(), AppearanceError> {
        let sliders = self
            .body
            .iter()
            .chain(&self.face)
            .chain([&self.wrinkles, &self.freckles]);
        for (offset, value) in self.slider_offsets().zip(sliders) {
            if *value > SLIDER_MAX {
                return Err(AppearanceError::Slider(offset));
            }
        }
        let f = FEATURES_START as u8;
        let checks = [
            (3, self.preset, limits.presets),
            (f, self.face_shape, limits.face_shapes),
            (f + 1, self.skin_tone, limits.skin_tones),
            (f + 2, self.eye_color, limits.eye_colors),
            (f + 3, self.hair_style, limits.hair_styles),
            (f + 4, self.hair_color, limits.hair_colors),
            (f + 5, self.beard_style, limits.beard_styles),
            (f + 6, self.brow_style, limits.brow_styles),
            (f + 9, self.scar, limits.scars),
            (f + 10, self.paint, limits.paints),
            (f + 11, self.tattoo, limits.tattoos),
        ];
        match checks.into_iter().find(|(_, value, limit)| value >= limit) {
            Some((offset, _, _)) => Err(AppearanceError::Identifier(offset)),
            None => Ok(()),
        }
    }

    /// Lowercase hex of the encoded recipe, as the account API carries it.
    pub fn to_hex(&self) -> String {
        const DIGITS: &[u8; 16] = b"0123456789abcdef";
        self.encode()
            .iter()
            .flat_map(|byte| {
                [
                    DIGITS[usize::from(byte >> 4)],
                    DIGITS[usize::from(byte & 15)],
                ]
            })
            .map(char::from)
            .collect()
    }

    /// Parses exactly `2 × APPEARANCE_BYTES` hex digits, then validates.
    pub fn from_hex(text: &str, limits: &AppearanceLimits) -> Result<Self, AppearanceError> {
        let text = text.as_bytes();
        if text.len() != APPEARANCE_BYTES * 2 {
            return Err(AppearanceError::Length);
        }
        let mut bytes = [0; APPEARANCE_BYTES];
        for (byte, pair) in bytes.iter_mut().zip(text.chunks_exact(2)) {
            *byte = (hex_digit(pair[0])? << 4) | hex_digit(pair[1])?;
        }
        Self::parse(&bytes, limits)
    }

    fn features(&self) -> [u8; 12] {
        [
            self.face_shape,
            self.skin_tone,
            self.eye_color,
            self.hair_style,
            self.hair_color,
            self.beard_style,
            self.brow_style,
            self.wrinkles,
            self.freckles,
            self.scar,
            self.paint,
            self.tattoo,
        ]
    }

    fn slider_offsets(&self) -> impl Iterator<Item = u8> {
        (BODY_START..FEATURES_START)
            .chain([FEATURES_START + 7, FEATURES_START + 8])
            .map(|offset| offset as u8)
    }
}

fn hex_digit(digit: u8) -> Result<u8, AppearanceError> {
    match digit {
        b'0'..=b'9' => Ok(digit - b'0'),
        b'a'..=b'f' => Ok(digit - b'a' + 10),
        _ => Err(AppearanceError::Hex),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMITS: AppearanceLimits = AppearanceLimits {
        presets: 6,
        face_shapes: 12,
        skin_tones: 16,
        eye_colors: 10,
        hair_styles: 24,
        hair_colors: 12,
        beard_styles: 12,
        brow_styles: 8,
        scars: 13,
        paints: 17,
        tattoos: 13,
    };

    fn sample() -> CharacterAppearance {
        CharacterAppearance {
            frame: BodyFrame::Feminine,
            preset: 5,
            body: [0, 100, 7, 50, 50, 50, 50, 50, 50, 50, 50, 50, 99],
            face: [100; FACE_SLIDERS],
            face_shape: 11,
            skin_tone: 15,
            eye_color: 9,
            hair_style: 23,
            hair_color: 11,
            beard_style: 11,
            brow_style: 7,
            wrinkles: 100,
            freckles: 0,
            scar: 12,
            paint: 16,
            tattoo: 12,
        }
    }

    #[test]
    fn adr0047_recipe_round_trips_through_bytes_and_hex() {
        let recipe = sample();
        let bytes = recipe.encode();
        assert_eq!(bytes.len(), APPEARANCE_BYTES);
        assert_eq!(CharacterAppearance::parse(&bytes, &LIMITS), Ok(recipe));
        assert_eq!(
            CharacterAppearance::from_hex(&recipe.to_hex(), &LIMITS),
            Ok(recipe)
        );
        assert_eq!(recipe.height_mm(), 1500);
        assert_eq!(CharacterAppearance::default().height_mm(), 1750);
    }

    #[test]
    fn adr0047_rejects_every_malformed_recipe() {
        let good = sample().encode();
        let reject = |edit: fn(&mut [u8; APPEARANCE_BYTES]), error| {
            let mut bytes = good;
            edit(&mut bytes);
            assert_eq!(CharacterAppearance::parse(&bytes, &LIMITS), Err(error));
        };
        reject(|b| b[0] = 2, AppearanceError::Schema);
        reject(|b| b[2] = 2, AppearanceError::Frame);
        reject(|b| b[47] = 1, AppearanceError::Reserved);
        reject(|b| b[4] = 101, AppearanceError::Slider(4));
        reject(|b| b[34] = 255, AppearanceError::Slider(34));
        reject(|b| b[42] = 101, AppearanceError::Slider(42));
        reject(|b| b[3] = 6, AppearanceError::Identifier(3));
        reject(|b| b[36] = 16, AppearanceError::Identifier(36));
        reject(|b| b[38] = 24, AppearanceError::Identifier(38));
        reject(|b| b[46] = 13, AppearanceError::Identifier(46));
        assert_eq!(
            CharacterAppearance::parse(&good[..47], &LIMITS),
            Err(AppearanceError::Length)
        );
        assert_eq!(
            CharacterAppearance::from_hex(&"G".repeat(96), &LIMITS),
            Err(AppearanceError::Hex)
        );
        assert_eq!(
            CharacterAppearance::from_hex(&"0".repeat(95), &LIMITS),
            Err(AppearanceError::Length)
        );
    }
}
