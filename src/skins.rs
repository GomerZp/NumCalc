//! Шкурки: цвета и форма клавиш. Не зависит от ОС.

#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub enum Shape {
    #[default]
    Flat,
    Round,
    /// выпуклые клавиши с фаской
    Bevel,
    /// скруглённые с плавным переходом цвета
    Glossy,
}

/// Цвета записаны как 0xRRGGBB.
pub struct Skin {
    pub name: &'static str,
    pub title: &'static str,
    pub shape: Shape,
    pub back: u32,
    pub text: u32,
    /// поля ввода и меню
    pub field: u32,
    pub field_text: u32,
    pub key: u32,
    pub key_text: u32,
    /// нажатая клавиша и пункт меню под мышью
    pub down: u32,
    pub border: u32,
    /// «=» и выбранная вкладка
    pub accent: u32,
    /// операции, функции, память, стирание
    pub groups: [u32; 4],
}

pub const SKINS: [Skin; 10] = [
    Skin {
        name: "light", title: "Светлая", shape: Shape::Flat,
        back: 0xF0F0F0, text: 0x141414, field: 0xFFFFFF, field_text: 0x141414, key: 0xFDFDFD, key_text: 0x141414,
        down: 0xCCE4F7, border: 0xB4B4B4, accent: 0xAFD7FA, groups: [0xCDE2FA, 0xE6E0F6, 0xD0EED6, 0xFAD4D0],
    },
    Skin {
        name: "dark", title: "Тёмная", shape: Shape::Flat,
        back: 0x202020, text: 0xEBEBEB, field: 0x2D2D2D, field_text: 0xEBEBEB, key: 0x373737, key_text: 0xEBEBEB,
        down: 0x5A5A5A, border: 0x555555, accent: 0x0064B4, groups: [0x284260, 0x3A3450, 0x284C38, 0x643030],
    },
    Skin {
        name: "classic", title: "Классика", shape: Shape::Bevel,
        back: 0xD4D0C8, text: 0x000000, field: 0xFFFFFF, field_text: 0x000000, key: 0xD4D0C8, key_text: 0x000000,
        down: 0xB8C4D8, border: 0x808080, accent: 0xA6CAF0, groups: [0xC4CCDC, 0xD0C8DC, 0xC4D8C4, 0xE4C0BC],
    },
    Skin {
        name: "glass", title: "Стекло", shape: Shape::Glossy,
        back: 0xC9DDF0, text: 0x10253C, field: 0xF7FBFF, field_text: 0x10253C, key: 0xDCE9F5, key_text: 0x10253C,
        down: 0xA8CDEE, border: 0x7E9DBB, accent: 0x7DBDF0, groups: [0xB4D3EF, 0xCDCBEB, 0xBCE0CE, 0xF0C2C0],
    },
    Skin {
        name: "midnight", title: "Полночь", shape: Shape::Round,
        back: 0x101A2E, text: 0xDCE6F8, field: 0x1A2740, field_text: 0xF0F5FF, key: 0x22314F, key_text: 0xE6EDFB,
        down: 0x3C5588, border: 0x34476E, accent: 0x2F62C0, groups: [0x1F4778, 0x40386E, 0x1E5450, 0x6E2C48],
    },
    Skin {
        name: "retro", title: "Ретро с ЖК", shape: Shape::Bevel,
        back: 0x3A3C40, text: 0xF0F0EA, field: 0xB8C8A0, field_text: 0x1A2414, key: 0x55585E, key_text: 0xFFFFFF,
        down: 0x2C3034, border: 0x1C1E20, accent: 0xA84E10, groups: [0x3E4650, 0x4C4658, 0x3C5648, 0x8E3430],
    },
    Skin {
        name: "terminal", title: "Терминал", shape: Shape::Flat,
        back: 0x050A05, text: 0x4CF06A, field: 0x000000, field_text: 0x5CFF7A, key: 0x0A160C, key_text: 0x4CF06A,
        down: 0x145024, border: 0x1E7A34, accent: 0x0E5C26, groups: [0x0C2A14, 0x10241E, 0x1C2C0C, 0x3A1C0A],
    },
    Skin {
        name: "sand", title: "Песок", shape: Shape::Round,
        back: 0xF1E6D2, text: 0x3C2C1A, field: 0xFFFBF2, field_text: 0x3C2C1A, key: 0xFBF4E6, key_text: 0x3C2C1A,
        down: 0xE8CC9C, border: 0xCBB48E, accent: 0xEBBE78, groups: [0xF0DAB2, 0xE9D6CC, 0xDCE2BE, 0xF2C4AE],
    },
    Skin {
        name: "mint", title: "Мята", shape: Shape::Glossy,
        back: 0xDDF0E8, text: 0x12382C, field: 0xFAFFFC, field_text: 0x12382C, key: 0xF0FAF5, key_text: 0x12382C,
        down: 0xA6DEC8, border: 0x8CC0AC, accent: 0x7ED4B2, groups: [0xC0E8DA, 0xD2DCF0, 0xD8ECBC, 0xF6CCC4],
    },
    Skin {
        name: "workshop", title: "Цех", shape: Shape::Bevel,
        back: 0x2B2E31, text: 0xF2F2F2, field: 0x1C1E20, field_text: 0xFFB347, key: 0x44494E, key_text: 0xF5F5F5,
        down: 0x6A4A20, border: 0x15171A, accent: 0xF08C1E, groups: [0x5A4630, 0x3E4A5A, 0x3C5444, 0x7A3028],
    },
];

pub fn index(name: &str) -> usize {
    SKINS.iter().position(|s| s.name == name).unwrap_or(0)
}

fn channels(c: u32) -> [u32; 3] {
    [c >> 16 & 255, c >> 8 & 255, c & 255]
}

/// Смесь двух цветов; part от 0 (первый) до 100 (второй).
pub fn mix(a: u32, b: u32, part: u32) -> u32 {
    let (a, b) = (channels(a), channels(b));
    (0..3).fold(0, |out, i| out << 8 | (a[i] * (100 - part) + b[i] * part) / 100)
}

/// Чёрный или белый — что лучше видно, если основной цвет текста сливается с фоном.
pub fn readable(text: u32, on: u32) -> u32 {
    if contrast(text, on) >= 4.5 {
        text
    } else if contrast(0, on) > contrast(0xFFFFFF, on) {
        0
    } else {
        0xFFFFFF
    }
}

/// Контраст по WCAG: 4,5 и больше — хорошо читается.
fn contrast(a: u32, b: u32) -> f64 {
    let light = |c: u32| {
        let part = |v: u32| {
            let v = f64::from(v) / 255.0;
            if v <= 0.03928 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        let [r, g, b] = channels(c);
        0.2126 * part(r) + 0.7152 * part(g) + 0.0722 * part(b) + 0.05
    };
    let (a, b) = (light(a), light(b));
    if a > b { a / b } else { b / a }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_skin_is_readable() {
        for s in &SKINS {
            assert!(contrast(s.text, s.back) >= 4.5, "{} фон", s.name);
            assert!(contrast(s.field_text, s.field) >= 4.5, "{} поле", s.name);
            for on in [s.key, s.down, s.groups[0], s.groups[1], s.groups[2], s.groups[3]] {
                assert!(contrast(s.key_text, on) >= 4.5, "{} {:06X}", s.name, on);
            }
            assert!(contrast(readable(s.key_text, s.accent), s.accent) >= 4.5, "{} =", s.name);
            assert_eq!(SKINS[index(s.name)].title, s.title);
        }
        assert_eq!(index("нет такой"), 0);
        assert_eq!(mix(0x000000, 0xFF8040, 50), 0x7F4020);
    }
}
