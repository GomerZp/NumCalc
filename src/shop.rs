//! Станочные расчёты с таблицами: допуски, шаровая фреза, винтовая, вес, твёрдость.
//! Не зависит от ОС.

use crate::calc::format;
use crate::lang::{self, tr};
use crate::t;
use crate::forms::{f, positive, r, Field, Op};
use std::f64::consts::PI;
use std::sync::Mutex;

// ---------- материалы ----------

#[derive(Clone, PartialEq, Debug)]
pub struct Material {
    pub name: String,
    /// г/см³
    pub density: f64,
    pub hb: Option<f64>,
}

/// Имя файла на каждом языке; читается тот, что есть.
pub const MATERIALS_FILES: [&str; 4] = ["Материалы.txt", "Матеріали.txt", "Materials.txt", "Materiały.txt"];

const MATERIALS_TEXT: [&str; 4] = [
    include_str!("materials_ru.txt"),
    include_str!("materials_uk.txt"),
    include_str!("materials_en.txt"),
    include_str!("materials_pl.txt"),
];

/// Начальный список; он же записывается в файл, когда пользователь решает его изменить.
pub fn materials_text() -> String {
    MATERIALS_TEXT[lang::current()].replace('\r', "")
}

/// Файл из Блокнота: UTF-8 или обычная кириллица Windows.
pub fn decode(bytes: &[u8]) -> String {
    if let Ok(s) = std::str::from_utf8(bytes) {
        return s.trim_start_matches('\u{feff}').to_string();
    }
    bytes
        .iter()
        .map(|&b| match b {
            0..=127 => b as char,
            0xC0..=0xFF => char::from_u32(0x410 + u32::from(b) - 0xC0).unwrap_or('?'),
            0xA8 => 'Ё',
            0xB8 => 'ё',
            0xB2 => 'І',
            0xB3 => 'і',
            0xAF => 'Ї',
            0xBF => 'ї',
            0xAA => 'Є',
            0xBA => 'є',
            0xA5 => 'Ґ',
            0xB4 => 'ґ',
            _ => ' ',
        })
        .collect()
}

pub fn parse_materials(text: &str) -> Vec<Material> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.starts_with(';'))
        .filter_map(|l| {
            let mut p = l.split(';').map(str::trim);
            let name = p.next().filter(|n| !n.is_empty())?.to_string();
            let density = positive(p.next()?)?;
            Some(Material { name, density, hb: p.next().and_then(positive) })
        })
        .take(500)
        .collect()
}

static MATERIALS: Mutex<Vec<Material>> = Mutex::new(Vec::new());

/// Возвращает true, если список изменился. Пустой файл — исходный список.
pub fn set_materials(text: Option<&str>) -> bool {
    let mut new = text.map(parse_materials).unwrap_or_default();
    if new.is_empty() {
        new = parse_materials(&materials_text());
    }
    let Ok(mut now) = MATERIALS.lock() else { return false };
    let changed = *now != new;
    *now = new;
    changed
}

fn material(i: usize) -> Option<Material> {
    MATERIALS.lock().ok()?.get(i).cloned()
}

/// Метка в списке выбора, вместо которой подставляются материалы.
pub const MATERIALS_MARK: &str = "@материалы";

pub fn expand(choices: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for c in choices {
        if *c == MATERIALS_MARK {
            out.extend(MATERIALS.lock().map(|m| m.iter().map(|x| x.name.clone()).collect::<Vec<_>>()).unwrap_or_default());
        } else {
            out.push(c.to_string());
        }
    }
    out
}

const fn choice(label: &'static str, choices: &'static [&'static str]) -> Field {
    Field { label, default: "0", choices }
}

// ---------- допуски ISO 286, мкм ----------

const IT_STEPS: [f64; 13] = [3.0, 6.0, 10.0, 18.0, 30.0, 50.0, 80.0, 120.0, 180.0, 250.0, 315.0, 400.0, 500.0];

/// IT3…IT16
const IT: [[f64; 13]; 14] = [
    [2.0, 2.5, 2.5, 3.0, 4.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.0, 13.0, 15.0],
    [3.0, 4.0, 4.0, 5.0, 6.0, 7.0, 8.0, 10.0, 12.0, 14.0, 16.0, 18.0, 20.0],
    [4.0, 5.0, 6.0, 8.0, 9.0, 11.0, 13.0, 15.0, 18.0, 20.0, 23.0, 25.0, 27.0],
    [6.0, 8.0, 9.0, 11.0, 13.0, 16.0, 19.0, 22.0, 25.0, 29.0, 32.0, 36.0, 40.0],
    [10.0, 12.0, 15.0, 18.0, 21.0, 25.0, 30.0, 35.0, 40.0, 46.0, 52.0, 57.0, 63.0],
    [14.0, 18.0, 22.0, 27.0, 33.0, 39.0, 46.0, 54.0, 63.0, 72.0, 81.0, 89.0, 97.0],
    [25.0, 30.0, 36.0, 43.0, 52.0, 62.0, 74.0, 87.0, 100.0, 115.0, 130.0, 140.0, 155.0],
    [40.0, 48.0, 58.0, 70.0, 84.0, 100.0, 120.0, 140.0, 160.0, 185.0, 210.0, 230.0, 250.0],
    [60.0, 75.0, 90.0, 110.0, 130.0, 160.0, 190.0, 220.0, 250.0, 290.0, 320.0, 360.0, 400.0],
    [100.0, 120.0, 150.0, 180.0, 210.0, 250.0, 300.0, 350.0, 400.0, 460.0, 520.0, 570.0, 630.0],
    [140.0, 180.0, 220.0, 270.0, 330.0, 390.0, 460.0, 540.0, 630.0, 720.0, 810.0, 890.0, 970.0],
    [250.0, 300.0, 360.0, 430.0, 520.0, 620.0, 740.0, 870.0, 1000.0, 1150.0, 1300.0, 1400.0, 1550.0],
    [400.0, 480.0, 580.0, 700.0, 840.0, 1000.0, 1200.0, 1400.0, 1600.0, 1850.0, 2100.0, 2300.0, 2500.0],
    [600.0, 750.0, 900.0, 1100.0, 1300.0, 1600.0, 1900.0, 2200.0, 2500.0, 2900.0, 3200.0, 3600.0, 4000.0],
];

/// Основные отклонения валов без знака: d…g — вниз, k…p — вверх.
const BASIC: [(char, [f64; 13]); 8] = [
    ('d', [20.0, 30.0, 40.0, 50.0, 65.0, 80.0, 100.0, 120.0, 145.0, 170.0, 190.0, 210.0, 230.0]),
    ('e', [14.0, 20.0, 25.0, 32.0, 40.0, 50.0, 60.0, 72.0, 85.0, 100.0, 110.0, 125.0, 135.0]),
    ('f', [6.0, 10.0, 13.0, 16.0, 20.0, 25.0, 30.0, 36.0, 43.0, 50.0, 56.0, 62.0, 68.0]),
    ('g', [2.0, 4.0, 5.0, 6.0, 7.0, 9.0, 10.0, 12.0, 14.0, 15.0, 17.0, 18.0, 20.0]),
    ('k', [0.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 3.0, 3.0, 4.0, 4.0, 4.0, 5.0]),
    ('m', [2.0, 4.0, 6.0, 7.0, 8.0, 9.0, 11.0, 13.0, 15.0, 17.0, 20.0, 21.0, 23.0]),
    ('n', [4.0, 8.0, 10.0, 12.0, 15.0, 17.0, 20.0, 23.0, 27.0, 31.0, 34.0, 37.0, 40.0]),
    ('p', [6.0, 12.0, 15.0, 18.0, 22.0, 26.0, 32.0, 37.0, 43.0, 50.0, 56.0, 62.0, 68.0]),
];

/// c, r, s меняются чаще: верхняя граница размера и три отклонения.
const FINE: [(f64, f64, f64, f64); 23] = [
    (3.0, 60.0, 10.0, 14.0), (6.0, 70.0, 15.0, 19.0), (10.0, 80.0, 19.0, 23.0), (18.0, 95.0, 23.0, 28.0),
    (30.0, 110.0, 28.0, 35.0), (40.0, 120.0, 34.0, 43.0), (50.0, 130.0, 34.0, 43.0), (65.0, 140.0, 41.0, 53.0),
    (80.0, 150.0, 43.0, 59.0), (100.0, 170.0, 51.0, 71.0), (120.0, 180.0, 54.0, 79.0), (140.0, 200.0, 63.0, 92.0),
    (160.0, 210.0, 65.0, 100.0), (180.0, 230.0, 68.0, 108.0), (200.0, 240.0, 77.0, 122.0), (225.0, 260.0, 80.0, 130.0),
    (250.0, 280.0, 84.0, 140.0), (280.0, 300.0, 94.0, 158.0), (315.0, 330.0, 98.0, 170.0), (355.0, 360.0, 108.0, 190.0),
    (400.0, 400.0, 114.0, 208.0), (450.0, 440.0, 126.0, 232.0), (500.0, 480.0, 132.0, 252.0),
];

/// (верхнее, нижнее) отклонение в мкм. Заглавная буква — отверстие.
fn deviations(size: f64, zone: &str) -> Option<(f64, f64)> {
    let split = zone.find(|c: char| c.is_ascii_digit())?;
    let (letter, grade) = zone.split_at(split);
    let grade: usize = grade.parse().ok()?;
    if !(size > 0.0 && size <= 500.0) || !(4..=16).contains(&grade) || (size < 1.0 && grade >= 14) {
        return None;
    }
    let step = IT_STEPS.iter().position(|&s| size <= s)?;
    let it = IT[grade - 3][step];
    let hole = letter.chars().all(|c| c.is_ascii_uppercase());
    let lower = letter.to_ascii_lowercase();
    if !hole && lower != letter {
        return None;
    }
    if lower == "js" {
        return Some((it / 2.0, -it / 2.0));
    }
    let mut chars = lower.chars();
    let (c, None) = (chars.next()?, chars.next()) else { return None };
    let fine = FINE.iter().find(|x| size <= x.0)?;
    let base = match c {
        'h' => 0.0,
        'c' => fine.1,
        'r' => fine.2,
        's' => fine.3,
        _ => BASIC.iter().find(|b| b.0 == c)?.1[step],
    };
    if c <= 'h' {
        return Some(if hole { (base + it, base) } else { (-base, -base - it) });
    }
    if !hole {
        // k точнее 4 и грубее 7 квалитета начинается от нуля
        let ei = if c == 'k' && !(4..=7).contains(&grade) { 0.0 } else { base };
        return Some((ei + it, ei));
    }
    // отверстия: поправка Δ = IT(n) − IT(n−1)
    let delta = if step == 0 { 0.0 } else { it - IT[grade - 4][step] };
    let corrected = grade <= if c <= 'n' { 8 } else { 7 };
    let es = match c {
        'k' if !corrected && step > 0 => return None,
        'n' if !corrected && step > 0 => 0.0,
        // исключение стандарта
        'm' if grade == 6 && step == 10 => -9.0,
        _ if corrected => delta - base,
        _ => -base,
    };
    Some((es, es - it))
}

fn mm(v: f64) -> String {
    format((v * 1e5).round() / 1e5)
}

fn signed(um: f64) -> String {
    let s = mm(um / 1000.0);
    if um > 0.0 { std::format!("+{}", s) } else { s }
}

/// «20 H7», «20 g6», «20 H7/g6».
fn tolerance(a: &[String]) -> Option<String> {
    // похожие русские буквы набирают вместо латинских
    let text: String = a[0]
        .chars()
        .map(|c| match c {
            'Н' => 'H', 'н' => 'h', 'К' => 'K', 'к' => 'k', 'М' => 'M', 'м' => 'm', 'Е' => 'E', 'е' => 'e',
            'Р' => 'P', 'р' => 'p', 'С' => 'C', 'с' => 'c', ',' => '.', c => c,
        })
        .filter(|c| !c.is_whitespace())
        .collect();
    let text = text.trim_start_matches(['Ø', 'ø', '⌀']);
    let (size, zones) = text.split_at(text.find(|c: char| c.is_ascii_alphabetic())?);
    let size: f64 = size.parse().ok()?;
    let mut out = Vec::new();
    let mut parts = Vec::new();
    for zone in zones.split('/') {
        let (up, low) = deviations(size, zone)?;
        let hole = zone.starts_with(|c: char| c.is_ascii_uppercase());
        parts.push((hole, up, low));
        out.push(std::format!("{} {}: {} / {}", tr(if hole { "Отв." } else { "Вал" }), zone, signed(up), signed(low)));
        out.push(t!("  {} … {}, середина {}", mm(size + low / 1000.0), mm(size + up / 1000.0), mm(size + (up + low) / 2000.0)));
    }
    match parts[..] {
        [_] => {}
        [(true, up, low), (false, es, ei)] => {
            let (most, least) = ((up - ei) / 1000.0, (low - es) / 1000.0);
            out.push(if least >= 0.0 {
                t!("Зазор: {} … {}", mm(least), mm(most))
            } else if most <= 0.0 {
                t!("Натяг: {} … {}", mm(-most), mm(-least))
            } else {
                t!("Зазор до {}, натяг до {}", mm(most), mm(-least))
            });
        }
        _ => return None,
    }
    Some(out.join("\r\n"))
}

// ---------- фрезы ----------

fn ball(a: &[String]) -> Option<String> {
    let (d, value, ap, vc) = (positive(&a[0])?, positive(&a[1])?, positive(&a[3])?, positive(&a[4])?);
    let (step, ridge) = if a[2] == "0" {
        let h = value / 1000.0;
        if h > d / 2.0 {
            return None;
        }
        (2.0 * (h * (d - h)).sqrt(), h)
    } else {
        if value > d {
            return None;
        }
        (value, d / 2.0 - (d * d / 4.0 - value * value / 4.0).sqrt())
    };
    let work = if ap >= d / 2.0 { d } else { 2.0 * (ap * (d - ap)).sqrt() };
    Some(t!(
        "Шаг между проходами: {} мм\r\nВысота гребешка: {} мкм\r\nРабочий диаметр: {} мм\r\nn = {} об/мин",
        r(step), r(ridge * 1000.0), r(work), r((1000.0 * vc / (PI * work)).round())
    ))
}

fn helix(a: &[String]) -> Option<String> {
    let (big, cutter, pitch, feed) = (positive(&a[1])?, positive(&a[2])?, positive(&a[3])?, positive(&a[4])?);
    let path = if a[0] == "0" { big - cutter } else { big + cutter };
    if path <= 0.0 {
        return None;
    }
    let center = feed * path / big;
    let turn = (PI * path).hypot(pitch);
    Some(t!(
        "Подача центра фрезы: {} мм/мин\r\nРадиус траектории: {} мм\r\nУгол врезания: {}°\r\nВремя витка: {} с",
        r(center), r(path / 2.0), r((pitch / (PI * path)).atan().to_degrees()), r(turn / center * 60.0)
    ))
}

// ---------- вес ----------

fn weight(a: &[String]) -> Option<String> {
    let m = material(a[0].parse().ok()?)?;
    let (x, l, n) = (positive(&a[2])?, positive(&a[4])?, positive(&a[5])?);
    let area = match a[1].as_str() {
        "0" => PI * x * x / 4.0,
        "1" => x * positive(&a[3])?,
        "2" => {
            let wall = positive(&a[3]).filter(|w| *w <= x / 2.0)?;
            PI * wall * (x - wall)
        }
        _ => x * x * 3f64.sqrt() / 2.0,
    };
    let volume = area * l / 1000.0;
    let one = volume * m.density / 1000.0;
    Some(t!("Вес одной: {} кг\r\nВсего: {} кг\r\nОбъём одной: {} см³\r\nПлотность: {} г/см³", r(one), r(one * n), r(volume), r(m.density)))
}

// ---------- твёрдость сталей ----------

/// (HRC, HV, HB) по ASTM E140, от мягких к твёрдым. HB выше 59 HRC не измеряют.
const HRC: [(f64, f64, f64); 49] = [
    (20.0, 238.0, 226.0), (21.0, 243.0, 231.0), (22.0, 248.0, 237.0), (23.0, 254.0, 243.0), (24.0, 260.0, 247.0),
    (25.0, 266.0, 253.0), (26.0, 272.0, 258.0), (27.0, 279.0, 264.0), (28.0, 286.0, 271.0), (29.0, 294.0, 279.0),
    (30.0, 302.0, 286.0), (31.0, 310.0, 294.0), (32.0, 318.0, 301.0), (33.0, 327.0, 311.0), (34.0, 336.0, 319.0),
    (35.0, 345.0, 327.0), (36.0, 354.0, 336.0), (37.0, 363.0, 344.0), (38.0, 372.0, 353.0), (39.0, 382.0, 362.0),
    (40.0, 392.0, 371.0), (41.0, 402.0, 381.0), (42.0, 412.0, 390.0), (43.0, 423.0, 400.0), (44.0, 434.0, 409.0),
    (45.0, 446.0, 421.0), (46.0, 458.0, 432.0), (47.0, 471.0, 443.0), (48.0, 484.0, 455.0), (49.0, 498.0, 469.0),
    (50.0, 513.0, 481.0), (51.0, 528.0, 496.0), (52.0, 544.0, 512.0), (53.0, 560.0, 525.0), (54.0, 577.0, 543.0),
    (55.0, 595.0, 560.0), (56.0, 613.0, 577.0), (57.0, 633.0, 595.0), (58.0, 653.0, 615.0), (59.0, 674.0, 634.0),
    (60.0, 697.0, 0.0), (61.0, 720.0, 0.0), (62.0, 746.0, 0.0), (63.0, 772.0, 0.0), (64.0, 800.0, 0.0),
    (65.0, 832.0, 0.0), (66.0, 865.0, 0.0), (67.0, 900.0, 0.0), (68.0, 940.0, 0.0),
];

/// (HV, предел прочности МПа) по ISO 18265.
const STRENGTH: [(f64, f64); 14] = [
    (80.0, 255.0), (100.0, 320.0), (150.0, 480.0), (200.0, 640.0), (240.0, 770.0), (300.0, 965.0), (350.0, 1125.0),
    (400.0, 1290.0), (420.0, 1350.0), (450.0, 1455.0), (500.0, 1630.0), (550.0, 1810.0), (600.0, 1995.0), (650.0, 2180.0),
];

fn between(points: impl Iterator<Item = (f64, f64)>, x: f64) -> Option<f64> {
    let p: Vec<_> = points.collect();
    p.windows(2).find(|w| w[0].0 <= x && x <= w[1].0).map(|w| w[0].1 + (w[1].1 - w[0].1) * (x - w[0].0) / (w[1].0 - w[0].0))
}

fn hb_points() -> impl Iterator<Item = (f64, f64)> {
    // мягче 20 HRC: HB ≈ 0,95 HV
    std::iter::once((80.0, 76.0)).chain(HRC.iter().filter(|p| p.2 > 0.0).map(|p| (p.1, p.2)))
}

fn hardness(a: &[String]) -> Option<String> {
    let chosen: usize = a[0].parse().ok()?;
    let mut head = String::new();
    let hv = if chosen > 0 {
        let m = material(chosen - 1)?;
        let Some(hb) = m.hb else {
            return Some(t!("Для материала не указана твёрдость.\r\nДопишите HB в списке материалов."));
        };
        if !(7.5..8.2).contains(&m.density) {
            return Some(t!("HB {} (из списка)\r\nПеревод в HRC и HV\r\nверен только для сталей", format(hb)));
        }
        head = t!("Из списка материалов\r\n");
        between(hb_points().map(|p| (p.1, p.0)), hb)?
    } else {
        let v = positive(&a[1])?;
        match a[2].as_str() {
            "0" => between(HRC.iter().map(|p| (p.0, p.1)), v)?,
            "1" => between(hb_points().map(|p| (p.1, p.0)), v)?,
            _ => Some(v).filter(|v| (80.0..=940.0).contains(v))?,
        }
    };
    let show = |v: Option<f64>, none: &str| v.map_or(none.to_string(), |v| format(v.round()));
    let hrc = between(HRC.iter().map(|p| (p.1, p.0)), hv).map(|v| (v * 10.0).round() / 10.0);
    Some(t!(
        "{}HRC {}\r\nHB {}\r\nHV {}\r\nПрочность ≈ {} МПа\r\n(примерно, для сталей)",
        head,
        hrc.map_or(t!("— (мягче 20)"), format),
        show(between(hb_points(), hv), tr("— (слишком твёрдо)")),
        show(Some(hv), ""),
        show(between(STRENGTH.iter().copied(), hv).map(|v| (v / 10.0).round() * 10.0), "—")
    ))
}

pub const TOLERANCE: Op = Op { title: "Допуски", fields: &[f("Размер и поле", "20 H7/g6")], run: tolerance };

pub const BALL: Op = Op {
    title: "Шар. фреза",
    fields: &[
        f("Фреза D, мм", "6"),
        f("Гребешок или шаг", "5"),
        choice("Что введено", &["гребешок, мкм", "шаг, мм"]),
        f("Глубина ap, мм", "0,3"),
        f("Скорость Vc, м/мин", "150"),
    ],
    run: ball,
};

pub const HELIX: Op = Op {
    title: "Винтовая",
    fields: &[
        choice("Обработка", &["внутри", "снаружи"]),
        f("Диаметр D, мм", "20"),
        f("Фреза d, мм", "12"),
        f("Шаг витка P, мм", "1,5"),
        f("Подача F, мм/мин", "600"),
    ],
    run: helix,
};

pub const WEIGHT: Op = Op {
    title: "Вес",
    fields: &[
        choice("Материал", &[MATERIALS_MARK]),
        choice("Форма", &["круг", "плита", "труба", "шестигранник"]),
        f("D, A или S, мм", "50"),
        f("B или стенка, мм", "20"),
        f("Длина L, мм", "100"),
        f("Количество, шт", "1"),
    ],
    run: weight,
};

pub const HARDNESS: Op = Op {
    title: "Твёрдость",
    fields: &[choice("Материал", &["ввести число", MATERIALS_MARK]), f("Число", "45"), choice("Шкала", &["HRC", "HB", "HV"])],
    run: hardness,
};

#[cfg(test)]
mod tests {
    use super::*;

    fn run(op: &Op, args: &[&str]) -> String {
        assert_eq!(op.fields.len(), args.len());
        let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        (op.run)(&args).map_or("err".into(), |s| s.replace("\r\n", "|"))
    }

    /// Сверка с опубликованными таблицами (Miki Pulley, JIS B 0401 = ISO 286).
    #[test]
    fn published_fits() {
        let holes = "\
            5 2 -6 3 -9 -1 -9 0 -12 -5 -13 -4 -16 -8 -20 -11 -23
            8 2 -7 5 -10 -3 -12 0 -15 -7 -16 -4 -19 -9 -24 -13 -28
            12 2 -9 6 -12 -4 -15 0 -18 -9 -20 -5 -23 -11 -29 -16 -34
            20 2 -11 6 -15 -4 -17 0 -21 -11 -24 -7 -28 -14 -35 -20 -41
            40 3 -13 7 -18 -4 -20 0 -25 -12 -28 -8 -33 -17 -42 -25 -50
            60 4 -15 9 -21 -5 -24 0 -30 -14 -33 -9 -39 -21 -51 -30 -60
            90 4 -18 10 -25 -6 -28 0 -35 -16 -38 -10 -45 -24 -59 -38 -73
            130 4 -21 12 -28 -8 -33 0 -40 -20 -45 -12 -52 -28 -68 -48 -88
            190 5 -24 13 -33 -8 -37 0 -46 -22 -51 -14 -60 -33 -79 -60 -106
            260 5 -27 16 -36 -9 -41 0 -52 -25 -57 -14 -66 -36 -88 -74 -126
            330 7 -29 17 -40 -10 -46 0 -57 -26 -62 -16 -73 -41 -98 -87 -144
            430 8 -32 18 -45 -10 -50 0 -63 -27 -67 -17 -80 -45 -108 -103 -166";
        let shafts = "\
            5 -30 -60 -20 -32 -10 -18 -4 -12 9 1 12 4 16 8 20 12 23 15
            8 -40 -76 -25 -40 -13 -22 -5 -14 10 1 15 6 19 10 24 15 28 19
            18 -50 -93 -32 -50 -16 -27 -6 -17 12 1 18 7 23 12 29 18 34 23
            30 -65 -117 -40 -61 -20 -33 -7 -20 15 2 21 8 28 15 35 22 41 28
            50 -80 -142 -50 -75 -25 -41 -9 -25 18 2 25 9 33 17 42 26 50 34
            65 -100 -174 -60 -90 -30 -49 -10 -29 21 2 30 11 39 20 51 32 60 41
            80 -100 -174 -60 -90 -30 -49 -10 -29 21 2 30 11 39 20 51 32 62 43
            100 -120 -207 -72 -107 -36 -58 -12 -34 25 3 35 13 45 23 59 37 73 51
            120 -120 -207 -72 -107 -36 -58 -12 -34 25 3 35 13 45 23 59 37 76 54
            140 -145 -245 -85 -125 -43 -68 -14 -39 28 3 40 15 52 27 68 43 88 63
            160 -145 -245 -85 -125 -43 -68 -14 -39 28 3 40 15 52 27 68 43 90 65
            180 -145 -245 -85 -125 -43 -68 -14 -39 28 3 40 15 52 27 68 43 93 68
            200 -170 -285 -100 -146 -50 -79 -15 -44 33 4 46 17 60 31 79 50 106 77
            225 -170 -285 -100 -146 -50 -79 -15 -44 33 4 46 17 60 31 79 50 109 80
            250 -170 -285 -100 -146 -50 -79 -15 -44 33 4 46 17 60 31 79 50 113 84
            280 -190 -320 -110 -162 -56 -88 -17 -49 36 4 52 20 66 34 88 56 126 94
            315 -190 -320 -110 -162 -56 -88 -17 -49 36 4 52 20 66 34 88 56 130 98
            355 -210 -350 -125 -182 -62 -98 -18 -54 40 4 57 21 73 37 98 62 144 108
            400 -210 -350 -125 -182 -62 -98 -18 -54 40 4 57 21 73 37 98 62 150 114
            450 -230 -385 -135 -198 -68 -108 -20 -60 45 5 63 23 80 40 108 68 166 126
            500 -230 -385 -135 -198 -68 -108 -20 -60 45 5 63 23 80 40 108 68 172 132";
        let zones = [("K6 K7 M6 M7 N6 N7 P7 R7", holes), ("d9 e7 f6 g6 k6 m6 n6 p6 r6", shafts)];
        for (names, table) in zones {
            for line in table.lines() {
                let v: Vec<f64> = line.split_whitespace().map(|x| x.parse().unwrap()).collect();
                assert_eq!(v.len(), 1 + 2 * names.split(' ').count());
                for (zone, want) in names.split(' ').zip(v[1..].chunks(2)) {
                    assert_eq!(deviations(v[0], zone), Some((want[0], want[1])), "{} {}", v[0], zone);
                }
            }
        }
    }

    #[test]
    fn tolerances() {
        assert_eq!(run(&TOLERANCE, &["20 H7/g6"]), "Отв. H7: +0.021 / 0|  20 … 20.021, середина 20.0105|Вал g6: -0.007 / -0.02|  19.98 … 19.993, середина 19.9865|Зазор: 0.007 … 0.041");
        assert!(run(&TOLERANCE, &["Ø20Н7/р6"]).ends_with("Натяг: 0.001 … 0.035"));
        assert!(run(&TOLERANCE, &["20 H7/k6"]).ends_with("Зазор до 0.019, натяг до 0.015"));
        assert!(run(&TOLERANCE, &["12,5 js6"]).starts_with("Вал js6: +0.0055 / -0.0055"));
        for bad in ["20", "H7", "20 H", "20 H99", "600 H7", "20 K9", "20 q6", "20 g6/H7", "20 H7/g6/g6", "", "20 hH7"] {
            assert_eq!(run(&TOLERANCE, &[bad]), "err", "{}", bad);
        }
        assert_eq!(deviations(20.0, "N9"), Some((0.0, -52.0)));
        assert_eq!(deviations(2.0, "N9"), Some((-4.0, -29.0)));
        assert_eq!(deviations(25.0, "R10"), Some((-28.0, -112.0)));
        assert_eq!(deviations(100.0, "E8"), Some((126.0, 72.0)));
        assert_eq!(deviations(300.0, "f9"), Some((-56.0, -186.0)));
    }

    #[test]
    fn cutters() {
        // D=10, гребешок 0,1 мм: 2·√(0,1·9,9)=1,98997
        assert!(run(&BALL, &["10", "100", "0", "1", "100"]).starts_with("Шаг между проходами: 1.99 мм|Высота гребешка: 100 мкм|Рабочий диаметр: 6 мм|n = 5305"));
        assert!(run(&BALL, &["10", "6", "1", "9", "100"]).starts_with("Шаг между проходами: 6 мм|Высота гребешка: 1000 мкм|Рабочий диаметр: 10 мм"));
        assert_eq!(run(&BALL, &["10", "11", "1", "1", "100"]), "err");
        assert!(run(&HELIX, &["0", "20", "10", "1", "500"]).starts_with("Подача центра фрезы: 250 мм/мин|Радиус траектории: 5 мм|Угол врезания: 1.8232°"));
        assert!(run(&HELIX, &["1", "20", "10", "1", "500"]).starts_with("Подача центра фрезы: 750 мм/мин|Радиус траектории: 15 мм"));
        assert_eq!(run(&HELIX, &["0", "10", "10", "1", "500"]), "err");
    }

    #[test]
    fn materials() {
        set_materials(Some("; примечание\nСталь; 7,85; 226\r\nМедь; 8,94\nплохая строка\nАлюминий;2.7;95\nПусто;;5\n"));
        assert_eq!(expand(&["x", MATERIALS_MARK]), ["x", "Сталь", "Медь", "Алюминий"]);
        assert!(run(&WEIGHT, &["0", "0", "100", "", "1000", "2"]).starts_with("Вес одной: 61.6538 кг|Всего: 123.3075 кг"));
        assert!(run(&WEIGHT, &["0", "1", "100", "10", "1000", "1"]).starts_with("Вес одной: 7.85 кг"));
        assert!(run(&WEIGHT, &["0", "2", "20", "10", "1000", "1"]).starts_with("Вес одной: 2.4662 кг"));
        assert!(run(&WEIGHT, &["0", "3", "10", "", "1000", "1"]).starts_with("Вес одной: 0.6798 кг"));
        assert_eq!(run(&WEIGHT, &["0", "2", "20", "11", "1000", "1"]), "err");
        assert!(run(&HARDNESS, &["1", "", "0"]).starts_with("Из списка материалов|HRC 20|HB 226|HV 238"));
        assert!(run(&HARDNESS, &["2", "", "0"]).starts_with("Для материала не указана"));
        assert!(run(&HARDNESS, &["3", "", "0"]).starts_with("HB 95 (из списка)"));
        assert!(!set_materials(Some("Сталь; 7,85; 226\nМедь; 8,94\nАлюминий;2.7;95")));
        let numbers = |t: &str| parse_materials(t).into_iter().map(|m| (m.density, m.hb)).collect::<Vec<_>>();
        for text in MATERIALS_TEXT {
            assert_eq!(numbers(text).len(), 18);
            assert_eq!(numbers(text), numbers(MATERIALS_TEXT[0]));
        }
        assert_eq!(decode(&[0xD1, 0xF2, 0xE0, 0xEB, 0xFC, 0x3B, 0xB3]), "Сталь;і");
    }

    #[test]
    fn steel_hardness() {
        assert!(run(&HARDNESS, &["0", "45", "0"]).starts_with("HRC 45|HB 421|HV 446|Прочность ≈ 1440 МПа"));
        assert!(run(&HARDNESS, &["0", "60", "0"]).starts_with("HRC 60|HB — (слишком твёрдо)|HV 697|Прочность ≈ — МПа"));
        assert!(run(&HARDNESS, &["0", "190", "1"]).starts_with("HRC — (мягче 20)|HB 190|HV 200|Прочность ≈ 640"));
        assert_eq!(run(&HARDNESS, &["0", "15", "0"]), "err");
        assert_eq!(run(&HARDNESS, &["0", "1000", "2"]), "err");
        assert!(HRC.windows(2).all(|w| w[1].0 == w[0].0 + 1.0 && w[1].1 > w[0].1 && (w[1].2 > w[0].2 || w[1].2 == 0.0)));
    }
}
