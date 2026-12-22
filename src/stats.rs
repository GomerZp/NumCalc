//! Статистический калькулятор. Не зависит от ОС.

use crate::calc::format;
use crate::forms::{f, num, Op};
use crate::t;

const SAMPLE: &str = "10,02; 10,05; 9,98; 10,01; 9,99";

/// Числа через ";" или пробел; запятая — дробная часть.
fn list(s: &str) -> Option<Vec<f64>> {
    let v: Option<Vec<f64>> = s.split(|c: char| c == ';' || c.is_whitespace()).filter(|p| !p.is_empty()).map(num).collect();
    v.filter(|v| !v.is_empty())
}

/// Восемь значащих цифр.
fn g(v: f64) -> String {
    format(std::format!("{:.7e}", v).parse().unwrap_or(v))
}

/// Пустое поле — значение не задано.
fn optional(s: &str) -> Option<Option<f64>> {
    if s.trim().is_empty() { Some(None) } else { num(s).map(Some) }
}

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len() as f64
}

/// Сумма квадратов отклонений; совпадающие числа дают ровно ноль.
fn spread(v: &[f64]) -> f64 {
    if v.iter().all(|x| *x == v[0]) {
        return 0.0;
    }
    let m = mean(v);
    v.iter().map(|x| (x - m).powi(2)).sum()
}

/// Стандартное отклонение по выборке (n−1).
fn deviation(v: &[f64]) -> Option<f64> {
    (v.len() > 1).then(|| (spread(v) / (v.len() - 1) as f64).sqrt())
}

/// Вероятность, что нормальная величина больше z.
fn upper_tail(z: f64) -> f64 {
    if z < 0.0 {
        return 1.0 - upper_tail(-z);
    }
    let density = (-z * z / 2.0).exp() / (2.0 * std::f64::consts::PI).sqrt();
    if z < 3.0 {
        let (mut term, mut sum, mut k) = (z, z, 1.0);
        while term > 1e-17 * sum {
            k += 2.0;
            term *= z * z / k;
            sum += term;
        }
        0.5 - density * sum
    } else {
        // цепная дробь: далёкий хвост без потери точности
        density / (1..=100).rev().fold(z, |t, k| z + f64::from(k) / t)
    }
}

fn ln_gamma(x: f64) -> f64 {
    const C: [f64; 6] = [76.18009172947146, -86.50532032941677, 24.01409824083091, -1.231739572450155, 0.001208650973866179, -0.000005395239384953];
    let t = x + 5.5;
    let sum = C.iter().zip(1..).fold(1.000000000190015, |s, (c, i)| s + c / (x + f64::from(i)));
    (x + 0.5) * t.ln() - t + (2.5066282746310005 * sum / x).ln()
}

/// Регуляризованная неполная бета-функция.
fn beta(a: f64, b: f64, x: f64) -> f64 {
    if x <= 0.0 || x >= 1.0 {
        return x.clamp(0.0, 1.0);
    }
    if x > (a + 1.0) / (a + b + 2.0) {
        return 1.0 - beta(b, a, 1.0 - x);
    }
    let front = (ln_gamma(a + b) - ln_gamma(a) - ln_gamma(b) + a * x.ln() + b * (1.0 - x).ln()).exp() / a;
    let (mut c, mut d) = (1.0, 1.0 / (1.0 - (a + b) * x / (a + 1.0)));
    let mut h = d;
    for m in 1..10_000 {
        let m = f64::from(m);
        let even = m * (b - m) * x / ((a + 2.0 * m - 1.0) * (a + 2.0 * m));
        let odd = -(a + m) * (a + b + m) * x / ((a + 2.0 * m) * (a + 2.0 * m + 1.0));
        d = 1.0 / (1.0 + even * d);
        c = 1.0 + even / c;
        h *= d * c;
        d = 1.0 / (1.0 + odd * d);
        c = 1.0 + odd / c;
        h *= d * c;
        if (d * c - 1.0).abs() < 1e-14 {
            break;
        }
    }
    front * h
}

/// Коэффициент Стьюдента: вероятность попасть в ±t равна `level`.
fn student(level: f64, df: f64) -> f64 {
    let outside = |t: f64| beta(df / 2.0, 0.5, df / (df + t * t));
    let (mut lo, mut hi) = (0.0, 1.0);
    while outside(hi) > 1.0 - level && hi < 1e12 {
        hi *= 2.0;
    }
    for _ in 0..100 {
        let mid = (lo + hi) / 2.0;
        if outside(mid) > 1.0 - level { lo = mid } else { hi = mid }
    }
    hi
}

pub const STATISTICS: &[Op] = &[
    Op {
        title: "Выборка",
        fields: &[f("Данные через ;", SAMPLE)],
        run: |a| {
            let mut v = list(&a[0])?;
            let sum: f64 = v.iter().sum();
            let (n, sigma, s) = (v.len(), (spread(&v) / v.len() as f64).sqrt(), deviation(&v));
            v.sort_by(f64::total_cmp);
            let median = if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 };
            Some(t!(
                "n = {}, сумма = {}\r\nСреднее: {}\r\nМедиана: {}\r\nМин {}, макс {}\r\nРазмах: {}\r\ns (выборка, n−1): {}\r\nσ (все данные, n): {}",
                n, g(sum), g(mean(&v)), g(median), g(v[0]), g(v[n - 1]), g(v[n - 1] - v[0]), s.map_or("—".into(), g), g(sigma)
            ))
        },
    },
    Op {
        title: "Cp, Cpk",
        fields: &[f("Данные через ;", SAMPLE), f("Нижний допуск", "9,9"), f("Верхний допуск", "10,1")],
        run: |a| {
            let v = list(&a[0])?;
            let (lo, hi) = (optional(&a[1])?, optional(&a[2])?);
            if lo.is_none() && hi.is_none() || lo.zip(hi).map_or(false, |(l, h)| l >= h) {
                return None;
            }
            let (m, s) = (mean(&v), deviation(&v)?);
            let outside = v.iter().filter(|x| lo.map_or(false, |l| **x < l) || hi.map_or(false, |h| **x > h)).count();
            let head = t!("Среднее: {}\r\ns = {}\r\n", g(m), g(s));
            if s == 0.0 {
                return Some(t!("{}Разброса нет, Cpk не определён\r\nВне допуска: {} из {}", head, outside, v.len()));
            }
            let zl = lo.map_or(f64::INFINITY, |l| (m - l) / s);
            let zh = hi.map_or(f64::INFINITY, |h| (h - m) / s);
            let cp = lo.zip(hi).map_or("—".into(), |(l, h)| short((h - l) / (6.0 * s)));
            let tail = |z: f64| if z.is_finite() { upper_tail(z) } else { 0.0 };
            Some(t!(
                "{}Cp = {}, Cpk = {}\r\nВне допуска: {} из {}\r\nОжидаемый брак: {} %",
                head, cp, short(zl.min(zh) / 3.0), outside, v.len(), percent(tail(zl) + tail(zh))
            ))
        },
    },
    Op {
        title: "Интервал",
        fields: &[f("Данные через ;", SAMPLE), f("Доверие, %", "95")],
        run: |a| {
            let v = list(&a[0])?;
            let level = num(&a[1]).filter(|p| *p > 0.0 && *p < 100.0)? / 100.0;
            let (m, s, n) = (mean(&v), deviation(&v)?, v.len() as f64);
            let t = student(level, n - 1.0);
            let e = t * s / n.sqrt();
            Some(t!("Среднее: {} ± {}\r\nот {}\r\nдо {}\r\nКоэф. Стьюдента: {}", g(m), g(e), g(m - e), g(m + e), short(t)))
        },
    },
    Op {
        title: "Регрессия",
        fields: &[f("X через ;", "1; 2; 3; 4"), f("Y через ;", "2,1; 3,9; 6,2; 7,8"), f("Прогноз для X", "5")],
        run: |a| {
            let (x, y, at) = (list(&a[0])?, list(&a[1])?, optional(&a[2])?);
            let (sx, sy) = (spread(&x), spread(&y));
            if x.len() != y.len() || x.len() < 2 || sx == 0.0 {
                return None;
            }
            let (mx, my) = (mean(&x), mean(&y));
            let sxy: f64 = x.iter().zip(&y).map(|(p, q)| (p - mx) * (q - my)).sum();
            let k = sxy / sx;
            let b = my - k * mx;
            let sign = if b < 0.0 { "−" } else { "+" };
            let r = if sy == 0.0 { None } else { Some((sxy / (sx * sy).sqrt()).clamp(-1.0, 1.0)) };
            let mut out = format!("y = {}·x {} {}\r\nr = {}\r\nR² = {}", g(k), sign, g(b.abs()), r.map_or("—".into(), g), r.map_or("—".into(), |r| g(r * r)));
            if let Some(at) = at {
                out += &format!("\r\ny({}) = {}", g(at), g(k * at + b));
            }
            Some(out)
        },
    },
    Op {
        title: "Нормальное",
        fields: &[f("Среднее", "10"), f("Отклонение σ", "0,02"), f("От (можно пусто)", "9,95"), f("До (можно пусто)", "10,05")],
        run: |a| {
            let (m, s) = (num(&a[0])?, num(&a[1]).filter(|v| *v > 0.0)?);
            let (lo, hi) = (optional(&a[2])?, optional(&a[3])?);
            if lo.zip(hi).map_or(false, |(l, h)| l >= h) {
                return None;
            }
            let below = lo.map_or(0.0, |l| upper_tail((m - l) / s));
            let above = hi.map_or(0.0, |h| upper_tail((h - m) / s));
            // вдали от середины вычитание теряло бы знаки
            let inside = match (lo, hi) {
                (Some(l), Some(h)) if l > m => upper_tail((l - m) / s) - upper_tail((h - m) / s),
                (Some(l), Some(h)) if h < m => upper_tail((m - h) / s) - upper_tail((m - l) / s),
                (Some(l), None) => upper_tail((l - m) / s),
                (None, Some(h)) => upper_tail((m - h) / s),
                _ => 1.0 - below - above,
            };
            Some(t!("Внутри: {} %\r\nМеньше: {} %\r\nБольше: {} %", percent(inside), percent(below), percent(above)))
        },
    },
    Op {
        title: "Взвешенное",
        fields: &[f("Значения через ;", "10; 20; 30"), f("Веса через ;", "1; 2; 1")],
        run: |a| {
            let (v, w) = (list(&a[0])?, list(&a[1])?);
            let total: f64 = w.iter().sum();
            if v.len() != w.len() || w.iter().any(|x| *x < 0.0) || total == 0.0 {
                return None;
            }
            let m = v.iter().zip(&w).map(|(x, k)| x * k).sum::<f64>() / total;
            Some(t!("Среднее: {}\r\nСумма весов: {}", g(m), g(total)))
        },
    },
];

fn short(v: f64) -> String {
    format((v * 1000.0).round() / 1000.0)
}

/// Проценты: у малых важны значащие цифры, у близких к 100 — знаки после запятой.
fn percent(p: f64) -> String {
    let v = p * 100.0;
    if v > 90.0 {
        format((v * 1e6).round() / 1e6)
    } else if v > 0.0 && v < 1e-6 {
        "< 0.000001".into()
    } else {
        format(std::format!("{:.3e}", v.max(0.0)).parse().unwrap_or(v))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(title: &str, args: &[&str]) -> String {
        let op = STATISTICS.iter().find(|o| o.title == title).unwrap();
        let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
        assert_eq!(op.fields.len(), args.len());
        (op.run)(&args).unwrap_or_else(|| "err".into())
    }

    fn near(a: f64, b: f64) {
        assert!((a - b).abs() <= 1e-6 * b.abs(), "{} {}", a, b);
    }

    #[test]
    fn tables() {
        // табличные значения
        near(upper_tail(1.0), 0.158655253931);
        near(upper_tail(1.96), 0.0249978951482);
        near(upper_tail(2.999999), 0.001349902465);
        near(upper_tail(3.0), 0.001349898032);
        near(upper_tail(6.0), 9.86587645e-10);
        near(student(0.95, 1.0), 12.7062047362);
        near(student(0.95, 4.0), 2.77644510520);
        near(student(0.99, 10.0), 3.16927267261);
        near(student(0.95, 1000.0), 1.96233908082);
    }

    #[test]
    fn statistics() {
        let out = run("Выборка", &["2 4;4; 4 5 5;7 9"]);
        assert_eq!(out.replace("\r\n", "|"), "n = 8, сумма = 40|Среднее: 5|Медиана: 4.5|Мин 2, макс 9|Размах: 7|s (выборка, n−1): 2.1380899|σ (все данные, n): 2");
        assert!(run("Выборка", &["10,5"]).contains("s (выборка, n−1): —"));
        assert_eq!(run("Выборка", &["1; x"]), "err");
        assert_eq!(run("Выборка", &[""]), "err");
        // среднее 10, s = 1
        let cp = run("Cp, Cpk", &["9; 10; 11", "7", "14"]);
        assert!(cp.contains("Cp = 1.167, Cpk = 1\r\nВне допуска: 0 из 3\r\nОжидаемый брак: 0.1382 %"), "{}", cp);
        assert!(run("Cp, Cpk", &["9; 10; 11", "", "13"]).contains("Cp = —, Cpk = 1\r\n"));
        assert!(run("Cp, Cpk", &["0,1; 0,1; 0,1", "0", "1"]).contains("Разброса нет"));
        assert_eq!(run("Cp, Cpk", &["9; 10", "5", "1"]), "err");
        assert_eq!(run("Cp, Cpk", &["9; 10", "", ""]), "err");
        let ci = run("Интервал", &["1; 2; 3; 4; 5", "95"]);
        assert!(ci.starts_with("Среднее: 3 ± 1.963243") && ci.ends_with("2.776"), "{}", ci);
        let line = run("Регрессия", &["1; 2; 3", "1; 3; 5", "10"]);
        assert_eq!(line.replace("\r\n", "|"), "y = 2·x − 1|r = 1|R² = 1|y(10) = 19");
        assert_eq!(run("Регрессия", &["1; 2", "1", ""]), "err");
        let n = run("Нормальное", &["0", "1", "-1", "1"]);
        assert_eq!(n.replace("\r\n", "|"), "Внутри: 68.27 %|Меньше: 15.87 %|Больше: 15.87 %");
        assert!(run("Нормальное", &["0", "1", "4", ""]).starts_with("Внутри: 0.003167 %"));
        assert!(run("Нормальное", &["0", "1", "", ""]).starts_with("Внутри: 100 %\r\nМеньше: 0 %"));
        assert!(run("Взвешенное", &["10; 20; 30", "1; 2; 5"]).starts_with("Среднее: 25\r\n"));
    }
}
