//! Станочный калькулятор, конвертер единиц, даты и время. Не зависит от ОС.

use crate::calc::{eval, eval_line, format, Angle};
use crate::lang::tr;
use crate::shop;
use crate::t;

/// Поле формы. Если `choices` не пуст, это список, значение — номер пункта.
pub struct Field {
    pub label: &'static str,
    pub default: &'static str,
    pub choices: &'static [&'static str],
}

pub struct Op {
    pub title: &'static str,
    pub fields: &'static [Field],
    pub run: fn(&[String]) -> Option<String>,
}

pub const fn f(label: &'static str, default: &'static str) -> Field {
    Field { label, default, choices: &[] }
}

const fn list(choices: &'static [&'static str]) -> Field {
    Field { label: "Из", default: "0", choices }
}

pub fn num(s: &str) -> Option<f64> {
    eval(s, Angle::Degrees, 0.0)
}

pub fn positive(s: &str) -> Option<f64> {
    num(s).filter(|&v| v > 0.0)
}

pub fn r(v: f64) -> String {
    format((v * 10000.0).round() / 10000.0)
}

// ---------- станочный ----------

pub const MACHINE: &[Op] = &[
    Op {
        title: "Обороты",
        fields: &[f("Диаметр D, мм", "10"), f("Скорость Vc, м/мин", "100")],
        run: |a| {
            let n = 1000.0 * positive(&a[1])? / (std::f64::consts::PI * positive(&a[0])?);
            Some(t!("n = {} об/мин", r(n.round())))
        },
    },
    Op {
        title: "Скорость",
        fields: &[f("Диаметр D, мм", "10"), f("Обороты n, об/мин", "3000")],
        run: |a| {
            let v = std::f64::consts::PI * positive(&a[0])? * positive(&a[1])? / 1000.0;
            Some(t!("Vc = {} м/мин", r(v)))
        },
    },
    Op {
        title: "Подача",
        fields: &[f("Обороты n, об/мин", "3000"), f("Число зубьев z", "4"), f("Подача на зуб fz, мм", "0,05")],
        run: |a| {
            let (n, z, fz) = (positive(&a[0])?, positive(&a[1])?, positive(&a[2])?);
            Some(t!("F = {} мм/мин\r\nна оборот {} мм", r(n * z * fz), r(z * fz)))
        },
    },
    Op {
        title: "Резьба",
        fields: &[f("Диаметр M, мм", "8"), f("Шаг P, мм", "1,25"), f("Обороты n", "500")],
        run: |a| {
            let (d, p, n) = (positive(&a[0])?, positive(&a[1])?, positive(&a[2])?);
            (p < d).then(|| {
                t!(
                    "Сверло под метчик: {} мм\r\nВнутр. диаметр гайки: {} мм\r\nПодача F = {} мм/мин",
                    r(d - p),
                    r(d - 1.082532 * p),
                    r(n * p)
                )
            })
        },
    },
    Op {
        title: "Съём",
        fields: &[f("Глубина ap, мм", "2"), f("Ширина ae, мм", "6"), f("Подача F, мм/мин", "600")],
        run: |a| {
            let q = positive(&a[0])? * positive(&a[1])? * positive(&a[2])? / 1000.0;
            Some(t!("Q = {} см³/мин", r(q)))
        },
    },
    Op {
        title: "Треугольник",
        fields: &[f("Катет a", "3"), f("Катет b", "4")],
        run: |a| {
            let (x, y) = (positive(&a[0])?, positive(&a[1])?);
            let angle = (x / y).atan().to_degrees();
            Some(t!("c = {}\r\nугол A = {}°\r\nугол B = {}°", r(x.hypot(y)), r(angle), r(90.0 - angle)))
        },
    },
    Op {
        title: "Отверстия",
        fields: &[
            f("Окружность D, мм", "100"),
            f("Число отверстий", "6"),
            f("Угол первого, °", "0"),
            f("Центр X", "0"),
            f("Центр Y", "0"),
        ],
        run: |a| {
            let radius = positive(&a[0])? / 2.0;
            let n = positive(&a[1]).filter(|n| n.fract() == 0.0 && *n <= 360.0)?;
            let (start, cx, cy) = (num(&a[2])?, num(&a[3])?, num(&a[4])?);
            // угол от оси X+ против часовой стрелки
            let lines = (0..n as u32).map(|i| {
                let t = (start + 360.0 * f64::from(i) / n).to_radians();
                format!("{}: X{} Y{}", i + 1, r(cx + radius * t.cos()), r(cy + radius * t.sin()))
            });
            Some(lines.collect::<Vec<_>>().join("\r\n"))
        },
    },
    Op {
        title: "Конус",
        fields: &[f("Диаметр D, мм", "40"), f("Диаметр d, мм", "30"), f("Длина L, мм", "100")],
        run: |a| {
            let (big, small, l) = (positive(&a[0])?, num(&a[1]).filter(|v| *v >= 0.0)?, positive(&a[2])?);
            (small < big).then(|| {
                let half = ((big - small) / (2.0 * l)).atan().to_degrees();
                t!("Конусность 1:{}\r\nУгол уклона: {}°\r\nПолный угол: {}°", r(l / (big - small)), r(half), r(2.0 * half))
            })
        },
    },
    Op {
        title: "Время",
        fields: &[f("Длина прохода, мм", "200"), f("Подача F, мм/мин", "600"), f("Число проходов", "5"), f("Холостой ход, с", "3")],
        run: |a| {
            let idle = num(&a[3]).filter(|v| *v >= 0.0)?;
            let cut = positive(&a[0])? / positive(&a[1])? * 60.0;
            let total = (cut + idle) * positive(&a[2]).filter(|n| n.fract() == 0.0)?;
            let s = total.round() as u64;
            Some(t!("Всего: {}\r\nВ минутах: {}\r\nРезание за проход: {} с", format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60), r(total / 60.0), r(cut)))
        },
    },
    Op {
        title: "Сверление",
        fields: &[f("Сверло D, мм", "10"), f("Глубина, мм", "20"), f("Угол при вершине, °", "118"), f("Перебег, мм", "0")],
        run: |a| {
            let angle = positive(&a[2]).filter(|v| *v <= 180.0)?;
            let over = num(&a[3]).filter(|v| *v >= 0.0)?;
            let tip = positive(&a[0])? / 2.0 / (angle / 2.0).to_radians().tan();
            Some(t!("Конус сверла: {} мм\r\nГлубина по вершине: {} мм", r(tip), r(positive(&a[1])? + tip + over)))
        },
    },
    Op {
        title: "Шерохов.",
        fields: &[f("Подача на оборот, мм", "0,1"), f("Радиус вершины, мм", "0,4")],
        run: |a| {
            let (s, radius) = (positive(&a[0])?, positive(&a[1])?);
            // высота гребешка между соседними дугами
            (s <= 2.0 * radius).then(|| {
                let rz = (radius - (radius * radius - s * s / 4.0).sqrt()) * 1000.0;
                t!("Rz ≈ {} мкм\r\nRa ≈ {} мкм\r\n(расчётные, без вибраций)", r(rz), r(rz * 0.2566))
            })
        },
    },
    shop::TOLERANCE,
    shop::BALL,
    shop::HELIX,
    shop::WEIGHT,
    shop::HARDNESS,
];

// ---------- конвертер ----------

/// (название, сколько базовых единиц в одной)
type Units = &'static [(&'static str, f64)];

const LENGTH: Units = &[("мм", 1.0), ("см", 10.0), ("м", 1000.0), ("км", 1e6), ("дюйм", 25.4), ("фут", 304.8), ("мил", 0.0254)];
const MASS: Units = &[("г", 1.0), ("кг", 1000.0), ("т", 1e6), ("фунт", 453.59237), ("унция", 28.349523125)];
const PRESSURE: Units = &[("Па", 1.0), ("кПа", 1e3), ("МПа", 1e6), ("бар", 1e5), ("атм", 101325.0), ("кгс/см²", 98066.5), ("psi", 6894.757293)];
const AREA: Units = &[("мм²", 1.0), ("см²", 100.0), ("м²", 1e6), ("га", 1e10), ("дюйм²", 645.16)];
const VOLUME: Units = &[("мл", 1.0), ("л", 1000.0), ("м³", 1e6), ("дюйм³", 16.387064), ("галлон США", 3785.411784)];
const SPEED: Units = &[("м/с", 1.0), ("км/ч", 1.0 / 3.6), ("м/мин", 1.0 / 60.0), ("миль/ч", 0.44704)];
const TORQUE: Units = &[("Н·м", 1.0), ("кгс·м", 9.80665), ("фунт·фут", 1.355818)];

fn convert(units: Units, a: &[String]) -> Option<String> {
    let base = num(&a[0])? * units.get(a[1].parse::<usize>().ok()?)?.1;
    Some(units.iter().map(|(n, k)| format!("{} {}", format(base / k), tr(n))).collect::<Vec<_>>().join("\r\n"))
}

fn temperature(a: &[String]) -> Option<String> {
    let v = num(&a[0])?;
    let c = match a[1].as_str() {
        "0" => v,
        "1" => (v - 32.0) / 1.8,
        _ => v - 273.15,
    };
    Some(format!("{} °C\r\n{} °F\r\n{} K", r(c), r(c * 1.8 + 32.0), r(c + 273.15)))
}

fn angle(a: &[String]) -> Option<String> {
    let v = num(&a[0])?;
    let deg = match a[1].as_str() {
        "0" => v,
        "1" => v.to_degrees(),
        _ => v * 0.9,
    };
    let dms = eval_line(&format!("DegToDMS({:.12})", deg), Angle::Degrees, 0.0)?.0;
    Some(t!("{}°\r\n{} рад\r\n{} град\r\n{}", format(deg), format(deg.to_radians()), format(deg / 0.9), dms))
}

macro_rules! unit_op {
    ($title:expr, $table:ident, [$($name:expr),*]) => {
        Op { title: $title, fields: &[f("Значение", "1"), list(&[$($name),*])], run: |a| convert($table, a) }
    };
}

pub const CONVERTER: &[Op] = &[
    unit_op!("Длина", LENGTH, ["мм", "см", "м", "км", "дюйм", "фут", "мил"]),
    unit_op!("Масса", MASS, ["г", "кг", "т", "фунт", "унция"]),
    unit_op!("Давление", PRESSURE, ["Па", "кПа", "МПа", "бар", "атм", "кгс/см²", "psi"]),
    Op { title: "°C °F K", fields: &[f("Значение", "20"), list(&["°C", "°F", "K"])], run: temperature },
    Op { title: "Угол", fields: &[f("Значение", "90"), list(&["градусы °", "радианы", "грады"])], run: angle },
    unit_op!("Площадь", AREA, ["мм²", "см²", "м²", "га", "дюйм²"]),
    unit_op!("Объём", VOLUME, ["мл", "л", "м³", "дюйм³", "галлон США"]),
    unit_op!("Скорость", SPEED, ["м/с", "км/ч", "м/мин", "миль/ч"]),
    unit_op!("Момент", TORQUE, ["Н·м", "кгс·м", "фунт·фут"]),
];

// ---------- даты и время ----------

/// Номер дня от 01.01.1970.
fn days(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    era * 146097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719468
}

fn civil(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, doy - (153 * mp + 2) / 5 + 1)
}

fn parts(s: &str) -> Option<Vec<i64>> {
    s.trim().split(['.', ',', '/', '-', ':']).map(|p| p.trim().parse().ok()).collect()
}

/// дд.мм.гггг
fn date(s: &str) -> Option<i64> {
    let &[d, m, y] = parts(s)?.as_slice() else { return None };
    if !(1..=9999).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let n = days(y, m, d);
    (civil(n) == (y, m, d)).then_some(n)
}

/// чч:мм в минутах
fn time(s: &str) -> Option<i64> {
    let &[h, m] = parts(s)?.as_slice() else { return None };
    ((0..=10000).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
}

fn weekday(n: i64) -> usize {
    (n + 3).rem_euclid(7) as usize // 0 = понедельник
}

const WEEKDAYS: [&str; 7] = ["понедельник", "вторник", "среда", "четверг", "пятница", "суббота", "воскресенье"];

fn clock(min: i64) -> String {
    format!("{}:{:02}", min / 60, min % 60)
}

pub const DATES: &[Op] = &[
    Op {
        title: "Между датами",
        fields: &[f("С даты", "@today"), f("По дату", "@today")],
        run: |a| {
            let (x, y) = (date(&a[0])?, date(&a[1])?);
            let (lo, hi) = (x.min(y), x.max(y));
            let n = hi - lo;
            let total = n + 1;
            let work = total / 7 * 5 + (lo..lo + total % 7).filter(|&d| weekday(d) < 5).count() as i64;
            Some(t!("Дней: {}\r\nНедель: {} и дней: {}\r\nРабочих дней (пн–пт,\r\nвключая обе даты): {}", y - x, n / 7, n % 7, work))
        },
    },
    Op {
        title: "Дата + дни",
        fields: &[f("Дата", "@today"), f("Прибавить дней", "30")],
        run: |a| {
            let add = num(&a[1]).filter(|v| v.fract() == 0.0 && v.abs() < 4e6)?;
            let n = date(&a[0])? + add as i64;
            let (y, m, d) = civil(n);
            (1..=9999).contains(&y).then(|| format!("{:02}.{:02}.{}\r\n{}", d, m, y, tr(WEEKDAYS[weekday(n)])))
        },
    },
    Op {
        title: "Смена",
        fields: &[f("Начало", "08:00"), f("Конец", "17:00"), f("Перерыв, мин", "60")],
        run: |a| {
            let (from, mut to) = (time(&a[0])?, time(&a[1])?);
            if to < from {
                to += 24 * 60; // ночная смена
            }
            let pause = num(&a[2]).filter(|v| *v >= 0.0)? as i64;
            let work = (to - from).checked_sub(pause).filter(|v| *v >= 0)?;
            Some(t!("Отработано: {}\r\nВ часах: {}", clock(work), r(work as f64 / 60.0)))
        },
    },
    Op {
        title: "Сумма времени",
        fields: &[f("Время 1", "01:30"), f("Время 2", "02:45"), f("Время 3", "00:00")],
        run: |a| {
            let sum = time(&a[0])? + time(&a[1])? + time(&a[2])?;
            Some(t!("Итого: {}\r\nВ часах: {}", clock(sum), r(sum as f64 / 60.0)))
        },
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    fn run(ops: &[Op], title: &str, args: &[&str]) -> String {
        let op = ops.iter().find(|o| o.title == title).unwrap();
        let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        (op.run)(&args).unwrap_or_else(|| "err".into())
    }

    #[test]
    fn machine() {
        assert_eq!(run(MACHINE, "Обороты", &["10", "100"]), "n = 3183 об/мин");
        assert!(run(MACHINE, "Подача", &["3000", "4", "0,05"]).starts_with("F = 600"));
        assert!(run(MACHINE, "Резьба", &["8", "1,25", "500"]).starts_with("Сверло под метчик: 6.75"));
        assert!(run(MACHINE, "Треугольник", &["3", "4"]).starts_with("c = 5\r\n"));
        assert_eq!(run(MACHINE, "Отверстия", &["100", "4", "0", "0", "0"]), "1: X50 Y0\r\n2: X0 Y50\r\n3: X-50 Y0\r\n4: X0 Y-50");
        assert_eq!(run(MACHINE, "Отверстия", &["100", "1", "30", "10", "-5"]), "1: X53.3013 Y20");
        assert_eq!(run(MACHINE, "Отверстия", &["100", "2,5", "0", "0", "0"]), "err");
        // Морзе 3: 1:19.922, уклон 1°26'16"
        let morse = run(MACHINE, "Конус", &["19,922", "18,922", "19,922"]);
        assert!(morse.starts_with("Конусность 1:19.922\r\nУгол уклона: 1.4377°"), "{}", morse);
        assert!(run(MACHINE, "Время", &["200", "600", "5", "3"]).starts_with("Всего: 0:01:55\r\nВ минутах: 1.9167"));
        assert_eq!(run(MACHINE, "Сверление", &["10", "20", "118", "0"]), "Конус сверла: 3.0043 мм\r\nГлубина по вершине: 23.0043 мм");
        assert_eq!(run(MACHINE, "Сверление", &["10", "20", "90", "1"]), "Конус сверла: 5 мм\r\nГлубина по вершине: 26 мм");
        assert!(run(MACHINE, "Сверление", &["10", "20", "180", "0"]).starts_with("Конус сверла: 0 мм"));
        assert!(run(MACHINE, "Шерохов.", &["0,1", "0,4"]).starts_with("Rz ≈ 3.1373 мкм\r\nRa ≈ 0.805"));
        assert_eq!(run(MACHINE, "Шерохов.", &["1", "0,4"]), "err");
    }

    #[test]
    fn units() {
        assert!(run(CONVERTER, "Длина", &["1", "4"]).starts_with("25.4 мм"));
        assert!(run(CONVERTER, "°C °F K", &["212", "1"]).starts_with("100 °C"));
        assert_eq!(run(CONVERTER, "Угол", &["50", "2"]), "45°\r\n0.785398163397 рад\r\n50 град\r\n45° 0' 0\"");
        assert!(run(CONVERTER, "Угол", &["-12.5125", "0"]).ends_with("-12° 30' 45\""));
        for op in CONVERTER.iter().filter(|o| o.title != "Угол") {
            let n = op.fields[1].choices.len();
            let out = (op.run)(&["1".into(), (n - 1).to_string()]).unwrap();
            assert_eq!(out.lines().count(), n, "{}", op.title);
            assert!(out.lines().last().unwrap().starts_with("1 "), "{}", op.title);
        }
    }

    #[test]
    fn dates() {
        assert!(run(DATES, "Между датами", &["21.12.2026", "27.12.2026"]).ends_with(": 5"));
        assert_eq!(run(DATES, "Дата + дни", &["31.12.2026", "1"]), "01.01.2027\r\nпятница");
        assert_eq!(run(DATES, "Дата + дни", &["29.02.2027", "1"]), "err");
        assert!(run(DATES, "Смена", &["22:00", "06:00", "30"]).starts_with("Отработано: 7:30"));
        assert!(run(DATES, "Сумма времени", &["1:30", "2,45", "0:00"]).starts_with("Итого: 4:15"));
    }
}
