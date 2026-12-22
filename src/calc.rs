//! Разбор и вычисление выражений. Не зависит от ОС.

use crate::lang::tr;
use std::cell::Cell;
use std::collections::{BTreeMap, HashMap};
use std::sync::{Mutex, OnceLock};

/// Единица углов на входе sin, cos… и на выходе arcsin, arccos…
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Angle {
    Degrees,
    Radians,
    /// 400 градов в полном круге
    Grads,
}

impl Angle {
    fn half_turn(self) -> f64 {
        match self {
            Angle::Degrees => 180.0,
            Angle::Radians => std::f64::consts::PI,
            Angle::Grads => 200.0,
        }
    }

    fn sin_cos(self, x: f64) -> (f64, f64) {
        let r = if self == Angle::Radians { x } else { (x % (2.0 * self.half_turn())) / self.half_turn() * std::f64::consts::PI };
        // sin(180°) и cos(90°) должны быть ровно нулём, а не 1e-16
        let snap = |v: f64| if r.abs() > 0.1 && v.abs() < 3e-16 * r.abs().max(1.0) { 0.0 } else { v };
        (snap(r.sin()), snap(r.cos()))
    }

    fn from_radians(self, r: f64) -> f64 {
        if self == Angle::Radians { r } else { r / std::f64::consts::PI * self.half_turn() }
    }
}

/// Функции и константы из файлов .udf: имя в нижнем регистре → (параметры, тело).
pub type Library = HashMap<String, (Vec<String>, String)>;

static LIBRARY: OnceLock<Library> = OnceLock::new();

/// Переменные M1, M2…; живут до выхода из программы.
static CELLS: Mutex<BTreeMap<u32, f64>> = Mutex::new(BTreeMap::new());

fn cell(n: u32) -> Option<f64> {
    CELLS.lock().ok()?.get(&n).copied()
}

/// Что сделать при нажатии Enter, кроме записи в историю.
#[derive(Debug, PartialEq)]
pub enum Action {
    None,
    Store(u32, f64),
    Clear(u32, u32),
}

pub fn apply(action: &Action) {
    let Ok(mut cells) = CELLS.lock() else { return };
    match *action {
        Action::None => {}
        Action::Store(n, v) => {
            cells.insert(n, v);
        }
        Action::Clear(a, b) => cells.retain(|&n, _| n < a || n > b),
    }
}

/// Строка целиком: присваивание `M1=…`, очистка переменных, результат-текст или число.
pub fn eval_line(src: &str, angle: Angle, vat: f64) -> Option<(String, Action)> {
    let src = src.trim();
    // «2+2=» — то же, что «2+2»
    let src = src.strip_suffix('=').unwrap_or(src).trim_end();
    if let Some((left, right)) = src.split_once('=') {
        let n = cell_number(&left.trim().to_ascii_lowercase())?;
        let v = eval(right, angle, vat)?;
        return Some((format(v), Action::Store(n, v)));
    }
    if let Some((name, inner)) = src.strip_suffix(')').and_then(|s| s.split_once('(')) {
        let name = name.trim().to_ascii_lowercase();
        let value = |s: &str| eval(s, angle, vat);
        match name.as_str() {
            "clearcell" => {
                let n = value(inner)? as u32;
                return Some((tr("очистить").into(), Action::Clear(n, n)));
            }
            "clearcells" => {
                let (a, b) = inner.split_once(';')?;
                return Some((tr("очистить").into(), Action::Clear(value(a)? as u32, value(b)? as u32)));
            }
            "sectotime" => {
                let t = value(inner)?.round() as i64;
                let (sign, t) = (if t < 0 { "-" } else { "" }, t.unsigned_abs());
                let text = std::format!("{}{}:{:02}:{:02}", sign, t / 3600, t / 60 % 60, t % 60);
                return Some((text, Action::None));
            }
            "degtodms" => {
                let d = value(inner)?;
                // сначала округляем до сотых секунды, чтобы не получить 60"
                let t = (d.abs() * 360_000.0).round() as u64;
                let sign = if d < 0.0 && t > 0 { "-" } else { "" };
                let text = std::format!("{}{}° {}' {}\"", sign, t / 360_000, t / 6000 % 60, format((t % 6000) as f64 / 100.0));
                return Some((text, Action::None));
            }
            "chr" => {
                let c = char::from_u32(value(inner)? as u32)?;
                return (!c.is_control()).then(|| (c.to_string(), Action::None));
            }
            _ => {}
        }
    }
    eval(src, angle, vat).map(|v| (format(v), Action::None))
}

fn cell_number(name: &str) -> Option<u32> {
    let digits = name.strip_prefix('m')?;
    (!digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit())).then(|| digits.parse().ok())?
}

/// Пробелы убираются, кроме текста в кавычках и места перед mod: "pi mod 3".
fn compact(src: &str) -> Vec<char> {
    let mut out = Vec::new();
    for (i, part) in src.split('"').enumerate() {
        if i > 0 {
            out.push('"');
        }
        if i % 2 == 1 {
            out.extend(part.chars());
            continue;
        }
        for (n, word) in part.split_whitespace().enumerate() {
            let is_mod = word.get(..3).map_or(false, |w| w.eq_ignore_ascii_case("mod"));
            if n > 0 && is_mod {
                out.push(' ');
            }
            out.extend(word.chars());
        }
    }
    out
}

pub fn set_library(lib: Library) {
    let _ = LIBRARY.set(lib);
}

/// Строки вида `имя=выражение` или `имя(X;Y)=выражение`. Строки с ";" в начале и
/// всё после "//" — комментарии. `internal` означает встроенную функцию.
pub fn parse_udf(text: &str, lib: &mut Library) {
    for line in text.lines() {
        let line = line.trim_start_matches('\u{feff}').trim();
        if line.starts_with(';') {
            continue;
        }
        let line = line.split("//").next().unwrap_or("");
        let Some((head, body)) = line.split_once('=') else { continue };
        let body: String = body.chars().filter(|c| !c.is_whitespace()).collect();
        if body.is_empty() || body.eq_ignore_ascii_case("internal") {
            continue;
        }
        let (name, params) = head.split_once('(').unwrap_or((head, ""));
        let params = params
            .trim()
            .trim_end_matches(')')
            .split(';')
            .map(|p| p.trim().to_ascii_lowercase())
            .filter(|p| !p.is_empty())
            .collect();
        lib.insert(name.trim().to_ascii_lowercase(), (params, body));
    }
}

pub fn eval(src: &str, angle: Angle, vat: f64) -> Option<f64> {
    let empty = Library::new();
    eval_with(LIBRARY.get().unwrap_or(&empty), src, angle, vat)
}

pub fn eval_with(lib: &Library, src: &str, angle: Angle, vat: f64) -> Option<f64> {
    // ограничение на число вызовов, чтобы самоссылающаяся функция не зависла
    let calls = Cell::new(10_000);
    let env = Env { lib, angle, vat, calls: &calls };
    run(env, src, Vec::new(), 0).filter(|v| v.is_finite())
}

#[derive(Clone, Copy)]
struct Env<'a> {
    lib: &'a Library,
    angle: Angle,
    vat: f64,
    calls: &'a Cell<u32>,
}

fn run(env: Env, src: &str, vars: Vec<(String, f64)>, depth: u32) -> Option<f64> {
    let mut p = Parser { s: compact(src), i: 0, depth, env, vars };
    let v = p.sum()?;
    (p.i == p.s.len()).then_some(v)
}

/// До 12 значащих цифр, без хвостовых нулей.
pub fn format(v: f64) -> String {
    if v == 0.0 {
        return "0".into();
    }
    let exp = v.abs().log10().floor() as i32;
    if !(-9..15).contains(&exp) {
        let s = std::format!("{:.11e}", v);
        let (m, e) = s.split_once('e').unwrap_or((&s, "0"));
        return std::format!("{}e{}", m.trim_end_matches('0').trim_end_matches('.'), e);
    }
    let decimals = (11 - exp).max(0) as usize;
    let mut s = format!("{:.*}", decimals, v);
    if s.contains('.') {
        s = s.trim_end_matches('0').trim_end_matches('.').to_string();
    }
    s
}

struct Parser<'a> {
    s: Vec<char>,
    i: usize,
    depth: u32,
    env: Env<'a>,
    /// значения параметров внутри функции из .udf
    vars: Vec<(String, f64)>,
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.s.get(self.i).copied()
    }

    fn eat(&mut self, c: char) -> bool {
        let found = self.peek() == Some(c);
        if found {
            self.i += 1;
        }
        found
    }

    fn word(&mut self) -> String {
        let start = self.i;
        while self.peek().map_or(false, |c| c.is_ascii_alphanumeric() || c == '_') {
            self.i += 1;
        }
        self.s[start..self.i].iter().collect::<String>().to_ascii_lowercase()
    }

    fn sum(&mut self) -> Option<f64> {
        let mut v = self.product()?.0;
        loop {
            let sign = if self.eat('+') {
                1.0
            } else if self.eat('-') {
                -1.0
            } else {
                return Some(v);
            };
            let (r, percent) = self.product()?;
            // 1200-15% означает «минус 15% от 1200»
            let add = sign * if percent { v * r } else { r };
            let next = v + add;
            // остаток двоичного округления: 0.1+0.2-0.3 = 0
            v = if next.abs() < 4.0 * f64::EPSILON * add.abs() { 0.0 } else { next };
        }
    }

    /// Второе значение: слагаемое целиком является процентом.
    fn product(&mut self) -> Option<(f64, bool)> {
        let (mut v, mut percent) = self.unary()?;
        loop {
            if self.eat('*') {
                v *= self.unary()?.0;
            } else if self.eat('/') {
                v /= self.unary()?.0;
            } else {
                self.eat(' ');
                let next = self.s.get(self.i..self.i + 3);
                if next.map_or(false, |w| w.iter().zip("mod".chars()).all(|(a, b)| a.to_ascii_lowercase() == b)) {
                    self.i += 3;
                    v %= self.unary()?.0;
                } else {
                    return Some((v, percent));
                }
            }
            percent = false;
        }
    }

    fn unary(&mut self) -> Option<(f64, bool)> {
        self.depth += 1;
        if self.depth > 100 {
            return None;
        }
        let r = if self.eat('-') {
            self.unary().map(|(v, p)| (-v, p))
        } else if self.eat('+') {
            self.unary()
        } else {
            self.power()
        };
        self.depth -= 1;
        r
    }

    fn power(&mut self) -> Option<(f64, bool)> {
        let mut v = self.atom()?;
        while self.eat('!') {
            v = factorial(v)?;
        }
        let percent = self.eat('%');
        if percent {
            v /= 100.0;
        }
        if self.eat('^') {
            return Some((v.powf(self.unary()?.0), false));
        }
        Some((v, percent))
    }

    fn group(&mut self) -> Option<f64> {
        if !self.eat('(') {
            return None;
        }
        let v = self.sum()?;
        // незакрытая скобка в конце строки допускается
        (self.eat(')') || self.peek().is_none()).then_some(v)
    }

    fn atom(&mut self) -> Option<f64> {
        match self.peek()? {
            '(' => self.group(),
            c if c.is_ascii_alphabetic() => {
                let name = self.word();
                self.named(&name)
            }
            _ => self.number(),
        }
    }

    fn number(&mut self) -> Option<f64> {
        let start = self.i;
        while self.peek().map_or(false, |c| c.is_ascii_digit() || c == '.' || c == ',') {
            self.i += 1;
        }
        // порядок: 9.46E15, 1e-3
        if self.i > start && matches!(self.peek(), Some('e' | 'E')) {
            let sign = matches!(self.s.get(self.i + 1), Some('+' | '-')) as usize;
            if self.s.get(self.i + 1 + sign).map_or(false, char::is_ascii_digit) {
                self.i += 1 + sign;
                while self.peek().map_or(false, |c| c.is_ascii_digit()) {
                    self.i += 1;
                }
            }
        }
        let n: String = self.s[start..self.i].iter().collect();
        n.replace(',', ".").parse().ok()
    }

    /// Аргументы в скобках через ";".
    fn args(&mut self) -> Option<Vec<f64>> {
        if !self.eat('(') {
            return None;
        }
        let mut all = vec![self.sum()?];
        while self.eat(';') {
            all.push(self.sum()?);
        }
        (self.eat(')') || self.peek().is_none()).then_some(all)
    }

    /// Текст в кавычках.
    fn text(&mut self) -> Option<String> {
        if !self.eat('"') {
            return None;
        }
        let start = self.i;
        while self.peek()? != '"' {
            self.i += 1;
        }
        self.i += 1;
        Some(self.s[start..self.i - 1].iter().collect())
    }

    fn string_function(&mut self, name: &str) -> Option<f64> {
        if !self.eat('(') {
            return None;
        }
        let first = self.text()?;
        let v = match name {
            "len" => first.chars().count() as f64,
            "ord" => f64::from(u32::from(first.chars().next()?)),
            _ => {
                if !self.eat(';') {
                    return None;
                }
                let second = self.text()?;
                // позиция считается с 1; 0 — не найдено
                second.find(&first).map_or(0.0, |b| (second[..b].chars().count() + 1) as f64)
            }
        };
        (self.eat(')') || self.peek().is_none()).then_some(v)
    }

    fn named(&mut self, name: &str) -> Option<f64> {
        if let Some(&(_, v)) = self.vars.iter().find(|v| v.0 == name) {
            return Some(v);
        }
        let env = self.env;
        if let Some((params, body)) = env.lib.get(name) {
            let args = if params.is_empty() { Vec::new() } else { self.args()? };
            env.calls.set(env.calls.get().checked_sub(1)?);
            if args.len() != params.len() || self.depth > 100 {
                return None;
            }
            let vars = params.iter().cloned().zip(args).collect();
            return run(env, body, vars, self.depth + 1);
        }
        match name {
            "pi" => Some(std::f64::consts::PI),
            "e" => Some(std::f64::consts::E),
            "len" | "ord" | "pos" => self.string_function(name),
            _ if cell_number(name).is_some() => cell(cell_number(name)?),
            "cellisempty" => {
                let a = self.args()?;
                (a.len() == 1).then(|| f64::from(u8::from(cell(a[0] as u32).is_none())))
            }
            _ => {
                let args = self.args()?;
                builtin(name, &args, env.angle, env.vat)
            }
        }
    }
}

fn builtin(name: &str, a: &[f64], angle: Angle, vat: f64) -> Option<f64> {
    let sin = |x: f64| angle.sin_cos(x).0;
    let cos = |x: f64| angle.sin_cos(x).1;
    let out = |x: f64| angle.from_radians(x);
    let n = a.len() as f64;
    let sum: f64 = a.iter().sum();
    let squares: f64 = a.iter().map(|x| x * x).sum();
    let spread: f64 = a.iter().map(|x| (x - sum / n).powi(2)).sum();
    let rate = vat / 100.0;
    if let Some(v) = finance(name, a) {
        return v.is_finite().then_some(v);
    }
    // функции с любым числом аргументов
    match name {
        "sum" => return Some(sum),
        "sumsq" => return Some(squares),
        "norm" => return Some(squares.sqrt()),
        "count" => return Some(n),
        "max" => return Some(a.iter().copied().fold(f64::MIN, f64::max)),
        "min" => return Some(a.iter().copied().fold(f64::MAX, f64::min)),
        "avg" => return Some(sum / n),
        "vart" => return Some(spread),
        // как в описании оригинала: Std — по совокупности, StdP — по выборке
        "varp" => return Some(spread / n),
        "std" => return Some((spread / n).sqrt()),
        "vars" => return Some(spread / (n - 1.0)),
        "gcd" => return whole(a)?.into_iter().reduce(gcd).map(|v| v as f64),
        "lcm" => {
            let r = whole(a)?.into_iter().try_fold(1u64, |x, y| if y == 0 { None } else { (x / gcd(x, y)).checked_mul(y) });
            return r.map(|v| v as f64);
        }
        "median" => {
            let mut v = a.to_vec();
            v.sort_by(f64::total_cmp);
            let m = v.len() / 2;
            return Some(if v.len() % 2 == 1 { v[m] } else { (v[m - 1] + v[m]) / 2.0 });
        }
        "stdp" => return Some((spread / (n - 1.0)).sqrt()),
        _ => {}
    }
    Some(match (name, a) {
        ("sin", &[x]) => sin(x),
        ("cos", &[x]) => cos(x),
        ("tan", &[x]) => sin(x) / cos(x),
        ("sec", &[x]) => 1.0 / cos(x),
        ("cosec", &[x]) => 1.0 / sin(x),
        ("sinh", &[x]) => x.sinh(),
        ("cosh", &[x]) => x.cosh(),
        ("tanh", &[x]) => x.tanh(),
        ("asin" | "arcsin", &[x]) => out(x.asin()),
        ("acos" | "arccos", &[x]) => out(x.acos()),
        ("atan" | "arctan", &[x]) => out(x.atan()),
        ("arcsec", &[x]) => out((1.0 / x).acos()),
        ("arccosec", &[x]) => out((1.0 / x).asin()),
        ("arcsinh", &[x]) => x.asinh(),
        ("arccosh", &[x]) => x.acosh(),
        ("arctanh", &[x]) => x.atanh(),
        ("hypot", &[x, y]) => x.hypot(y),
        ("ln", &[x]) => x.ln(),
        ("exp", &[x]) => x.exp(),
        ("log2", &[x]) => x.log2(),
        ("log" | "log10", &[x]) => x.log10(),
        ("log", &[base, x]) => x.ln() / base.ln(),
        ("sqr", &[x]) => x * x,
        ("sqrt", &[x]) => x.sqrt(),
        ("fact", &[x]) => factorial(x)?,
        ("abs", &[x]) => x.abs(),
        ("round", &[x]) => x.round(),
        ("round", &[x, digits]) => {
            let k = 10f64.powi(digits as i32);
            round_half(x * k) / k
        }
        ("trunc" | "int", &[x]) => x.trunc(),
        ("frac", &[x]) => x.fract(),
        ("odd", &[x]) => f64::from((x.trunc() % 2.0 != 0.0) as u8),
        ("sign", &[x]) => {
            if x == 0.0 {
                0.0
            } else {
                x.signum()
            }
        }
        ("floor", &[x]) => x.floor(),
        ("ceil", &[x]) => x.ceil(),
        ("cbrt", &[x]) => x.cbrt(),
        // корень степени n; нечётный — и из отрицательного числа
        ("root", &[x, n]) if x < 0.0 && n % 2.0 != 0.0 && n.fract() == 0.0 => -(-x).powf(1.0 / n),
        ("root", &[x, n]) => x.powf(1.0 / n),
        ("arctan2", &[y, x]) => out(y.atan2(x)),
        ("ncr" | "npr", &[n, k]) => {
            whole(a)?;
            if k > n || k > 1000.0 {
                return None;
            }
            let r = (0..k as u32).fold(1.0, |v, i| {
                let v = v * (n - f64::from(i));
                if name == "ncr" { v / f64::from(i + 1) } else { v }
            });
            r.round()
        }
        ("degtorad", &[x]) => x.to_radians(),
        ("radtodeg", &[x]) => x.to_degrees(),
        ("gradtorad", &[x]) => x * std::f64::consts::PI / 200.0,
        ("radtograd", &[x]) => x * 200.0 / std::f64::consts::PI,
        ("degtograd", &[x]) => x / 0.9,
        ("gradtodeg", &[x]) => x * 0.9,
        ("timetosec", &[h, m, s]) => (sixty(h, m, s) * 3600.0 * 1e6).round() / 1e6,
        ("dmstodeg", &[d, m, s]) => sixty(d, m, s),
        ("money", &[x]) => round_half(x * 100.0) / 100.0,
        ("vat", &[x]) => x * (1.0 + rate),
        ("novat", &[x]) => x / (1.0 + rate),
        ("vatin", &[x]) => x * rate / (1.0 + rate),
        _ => return None,
    })
}

/// Будущая стоимость по правилам Excel/VB: выплаты со знаком «минус».
fn fv(r: f64, n: f64, pmt: f64, pv: f64, due: f64) -> f64 {
    if r == 0.0 {
        return -(pv + pmt * n);
    }
    let g = (1.0 + r).powf(n);
    -(pv * g + pmt * (1.0 + r * due) * (g - 1.0) / r)
}

fn paymt(r: f64, n: f64, pv: f64, fut: f64, due: f64) -> f64 {
    if r == 0.0 {
        return -(pv + fut) / n;
    }
    let g = (1.0 + r).powf(n);
    -(fut + pv * g) * r / ((1.0 + r * due) * (g - 1.0))
}

fn ipaymt(r: f64, per: f64, n: f64, pv: f64, fut: f64, due: f64) -> f64 {
    if per < 1.0 || per > n || (due != 0.0 && per == 1.0) {
        return if per == 1.0 { 0.0 } else { f64::NAN };
    }
    let pmt = paymt(r, n, pv, fut, due);
    if due == 0.0 {
        fv(r, per - 1.0, pmt, pv, due) * r
    } else {
        (fv(r, per - 2.0, pmt, pv, due) - pmt) * r
    }
}

/// Корень уравнения методом секущих.
fn solve(guess: f64, f: impl Fn(f64) -> f64) -> f64 {
    let (mut a, mut b) = (guess, guess + 0.001);
    let (mut fa, mut fb) = (f(a), f(b));
    for _ in 0..100 {
        if (fb - fa).abs() < f64::EPSILON {
            break;
        }
        let c = b - fb * (b - a) / (fb - fa);
        a = b;
        fa = fb;
        b = c;
        fb = f(b);
        if (b - a).abs() < 1e-12 {
            return b;
        }
    }
    if fb.abs() < 1e-6 { b } else { f64::NAN }
}

fn npv(r: f64, flows: &[f64], first: i32) -> f64 {
    flows.iter().zip(first..).map(|(c, i)| c / (1.0 + r).powi(i)).sum()
}

/// 1.005·100 в двоичном виде чуть меньше 100.5; небольшая поправка возвращает её.
fn round_half(v: f64) -> f64 {
    (v + v * 4.0 * f64::EPSILON).round()
}

/// Часы/градусы, минуты, секунды; знак берётся у первого числа.
fn sixty(d: f64, m: f64, s: f64) -> f64 {
    let v = d.abs() + m / 60.0 + s / 3600.0;
    if d.is_sign_negative() { -v } else { v }
}

/// Целые неотрицательные до 2^53.
fn whole(a: &[f64]) -> Option<Vec<u64>> {
    a.iter().map(|&x| (x >= 0.0 && x <= 9e15 && x.fract() == 0.0).then_some(x as u64)).collect()
}

fn gcd(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { gcd(b, a % b) }
}

fn finance(name: &str, a: &[f64]) -> Option<f64> {
    Some(match (name, a) {
        ("fval", &[r, n, pmt, pv, due]) => fv(r, n, pmt, pv, due),
        ("pval", &[r, n, pmt, fut, due]) => {
            if r == 0.0 {
                -(fut + pmt * n)
            } else {
                let g = (1.0 + r).powf(n);
                -(fut + pmt * (1.0 + r * due) * (g - 1.0) / r) / g
            }
        }
        ("paymt", &[r, n, pv, fut, due]) => paymt(r, n, pv, fut, due),
        ("nper", &[r, pmt, pv, fut, due]) => {
            if r == 0.0 {
                -(pv + fut) / pmt
            } else {
                let p = pmt * (1.0 + r * due);
                ((p - fut * r) / (p + pv * r)).ln() / (1.0 + r).ln()
            }
        }
        ("ipaymt", &[r, per, n, pv, fut, due]) => ipaymt(r, per, n, pv, fut, due),
        ("ppaymt", &[r, per, n, pv, fut, due]) => paymt(r, n, pv, fut, due) - ipaymt(r, per, n, pv, fut, due),
        ("irate", &[n, pmt, pv, fut, due]) => solve(0.1, |r| fv(r, n, pmt, pv, due) - fut),
        ("irr", [guess, flows @ ..]) if flows.len() > 1 => solve(*guess, |r| npv(r, flows, 0)),
        // PaymentTime: 0 — платежи в конце периода, 1 — в начале
        ("npv", [r, due, flows @ ..]) if !flows.is_empty() => npv(*r, flows, if *due == 0.0 { 1 } else { 0 }),
        ("sln", &[cost, salvage, life]) => (cost - salvage) / life,
        ("syd", &[cost, salvage, life, per]) => (cost - salvage) * (life - per + 1.0) * 2.0 / (life * (life + 1.0)),
        ("ddb", &[cost, salvage, life, per]) if (1.0..=1000.0).contains(&per) => {
            let (mut book, mut part) = (cost, 0.0);
            for _ in 0..per as u32 {
                part = (book * 2.0 / life).min(book - salvage).max(0.0);
                book -= part;
            }
            part
        }
        _ => return None,
    })
}

fn factorial(v: f64) -> Option<f64> {
    (v >= 0.0 && v <= 170.0 && v.fract() == 0.0).then(|| (1..=v as u32).map(f64::from).product())
}

/// Целые 64 бита для режима программиста: 0x 0b 0o, and or xor not << >>.
pub fn eval_int(src: &str) -> Option<i64> {
    let mut p = Int { s: src.to_ascii_lowercase().chars().collect(), i: 0, depth: 0 };
    let v = p.level(0)?;
    p.space();
    (p.i == p.s.len()).then_some(v)
}

/// Бинарные операции от слабых к сильным.
const LEVELS: [&[&str]; 6] =
    [&["or", "|"], &["xor"], &["and", "&"], &["<<", ">>"], &["+", "-"], &["*", "/", "mod"]];

struct Int {
    s: Vec<char>,
    i: usize,
    depth: u32,
}

impl Int {
    fn space(&mut self) {
        while self.s.get(self.i).map_or(false, |c| c.is_whitespace()) {
            self.i += 1;
        }
    }

    fn eat(&mut self, t: &str) -> bool {
        self.space();
        let n = t.chars().count();
        let found = self.s.get(self.i..self.i + n).map_or(false, |x| x.iter().copied().eq(t.chars()));
        if found {
            self.i += n;
        }
        found
    }

    fn level(&mut self, l: usize) -> Option<i64> {
        if l == LEVELS.len() {
            return self.unary();
        }
        let mut v = self.level(l + 1)?;
        while let Some(op) = LEVELS[l].iter().find(|op| self.eat(op)) {
            let r = self.level(l + 1)?;
            v = match *op {
                "or" | "|" => v | r,
                "xor" => v ^ r,
                "and" | "&" => v & r,
                "<<" => v.checked_shl(u32::try_from(r).ok()?)?,
                ">>" => v.checked_shr(u32::try_from(r).ok()?)?,
                "+" => v.wrapping_add(r),
                "-" => v.wrapping_sub(r),
                "*" => v.wrapping_mul(r),
                "/" => v.checked_div(r)?,
                _ => v.checked_rem(r)?,
            };
        }
        Some(v)
    }

    fn unary(&mut self) -> Option<i64> {
        self.depth += 1;
        if self.depth > 100 {
            return None;
        }
        let v = if self.eat("-") {
            self.unary()?.wrapping_neg()
        } else if self.eat("not") || self.eat("~") {
            !self.unary()?
        } else if self.eat("(") {
            let v = self.level(0)?;
            self.space();
            if !self.eat(")") && self.i < self.s.len() {
                return None;
            }
            v
        } else {
            self.number()?
        };
        self.depth -= 1;
        Some(v)
    }

    fn number(&mut self) -> Option<i64> {
        let radix = if self.eat("0x") {
            16
        } else if self.eat("0b") {
            2
        } else if self.eat("0o") {
            8
        } else {
            10
        };
        let start = self.i;
        while self.s.get(self.i).map_or(false, |c| c.is_digit(radix)) {
            self.i += 1;
        }
        let text: String = self.s[start..self.i].iter().collect();
        u64::from_str_radix(&text, radix).ok().map(|v| v as i64)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn integers() {
        for (src, want) in [
            ("0xFF and 0x0F", Some(15)),
            ("1 << 4 | 1", Some(17)),
            ("not 0", Some(-1)),
            ("0b101 xor 0o7", Some(2)),
            ("(2+3)*4 mod 7", Some(6)),
            ("1/0", None),
            ("2+", None),
        ] {
            assert_eq!(super::eval_int(src), want, "{}", src);
        }
    }

    use super::*;

    fn run(s: &str) -> String {
        eval(s, Angle::Degrees, 20.0).map(format).unwrap_or_else(|| "err".into())
    }

    #[test]
    fn expressions() {
        for (src, want) in [
            ("2+2*2", "6"),
            ("(2+3)*4^2", "80"),
            ("-2^2", "-4"),
            ("2^-1", "0.5"),
            ("1200-15%", "1020"),
            ("200*10%", "20"),
            ("0,1+0.2", "0.3"),
            ("sqrt(16)+sin(30)", "4.5"),
            ("10 mod 3", "1"),
            ("(2+3", "5"),
            ("1/0", "err"),
            ("5!", "120"),
            ("asin(0.5)", "30"),
            ("vat(100)", "120"),
            ("novat(120)", "100"),
            ("vatin(120)", "20"),
            ("money(2/3)", "0.67"),
            ("2+", "err"),
            ("", "err"),
        ] {
            assert_eq!(run(src), want, "{}", src);
        }
    }

    #[test]
    fn udf() {
        let mut lib = Library::new();
        parse_udf("; x=1\nE=Exp(1) // e\nMileToKm(X)=X*1.609344 //km\nLY(X)=X*9.46E15\nSin(X)=internal\nLoop(X)=Loop(X)+Loop(X)\n", &mut lib);
        let run = |s: &str| eval_with(&lib, s, Angle::Degrees, 20.0).map(format).unwrap_or_else(|| "err".into());
        for (src, want) in [
            ("MileToKm(10)", "16.09344"),
            ("miletokm(5+5)*2", "32.18688"),
            ("ln(E)", "1"),
            ("LY(1)/1e15", "9.46"),
            ("Sin(30)", "0.5"),
            ("Max(1;7;3)+Log(2;8)", "10"),
            ("Round(2/3;3)", "0.667"),
            ("Loop(1)", "err"),
            ("MileToKm(1;2)", "err"),
            ("10 mod 3", "1"),
        ] {
            assert_eq!(run(src), want, "{}", src);
        }
    }

    #[test]
    fn finances() {
        for (src, want) in [
            ("Paymt(0.01;12;1000;0;0)", -88.848788678),
            ("FVal(0.005;10;-200;-500;1)", 2581.403374061),
            ("PVal(0.01;12;-88.848788678;0;0)", 1000.0),
            ("NPer(0.01;-100;-1000;10000;1)", 59.673865674),
            ("IPaymt(0.1/12;1;36;8000;0;0)", -66.666666667),
            ("IPaymt(0.1;1;3;8000;0;0)+PPaymt(0.1;1;3;8000;0;0)-Paymt(0.1;3;8000;0;0)", 0.0),
            ("IRate(48;-200;8000;0;0)", 0.0077014725),
            ("IRR(0.1;-70000;12000;15000;18000;21000;26000)", 0.086630948),
            ("NPV(0.1;0;-10000;3000;4200;6800)", 1188.443412),
            ("SLN(30000;7500;10)", 2250.0),
            ("SYD(30000;7500;10;1)", 4090.909090909),
            ("DDB(2400;300;10;1)", 480.0),
        ] {
            let got = eval(src, Angle::Degrees, 20.0).unwrap_or(f64::NAN);
            assert!((got - want).abs() < 1e-6, "{} = {}", src, got);
        }
    }

    #[test]
    fn lines() {
        let line = |s: &str| eval_line(s, Angle::Degrees, 20.0).map(|r| r.0).unwrap_or_else(|| "err".into());
        assert_eq!(line("SecToTime(3661)"), "1:01:01");
        assert_eq!(line("DegToDMS(12.5125)"), "12° 30' 45\"");
        assert_eq!(line("Chr(65)"), "A");
        assert_eq!(line("Len(\"a b\")+Ord(\"A\")+Pos(\"b\";\"abc\")"), "70");
        let (_, store) = eval_line("M7 = 2+3", Angle::Degrees, 20.0).unwrap();
        assert_eq!(line("M7"), "err");
        apply(&store);
        assert_eq!(line("m7*2+CellIsEmpty(7)"), "10");
        apply(&eval_line("ClearCells(1;9)", Angle::Degrees, 20.0).unwrap().1);
        assert_eq!(line("CellIsEmpty(7)"), "1");
    }

    #[test]
    fn angles() {
        let at = |s: &str, a: Angle| eval(s, a, 20.0).map(format).unwrap_or_else(|| "err".into());
        for (src, a, want) in [
            ("sin(180)", Angle::Degrees, "0"),
            ("cos(90)", Angle::Degrees, "0"),
            ("tan(90)", Angle::Degrees, "err"),
            ("tan(45)", Angle::Degrees, "1"),
            ("sin(3600030)", Angle::Degrees, "0.5"),
            ("sin(0.000001)", Angle::Degrees, "0.0000000174532925199"),
            ("sin(100)", Angle::Grads, "1"),
            ("cos(200)", Angle::Grads, "-1"),
            ("tan(50)", Angle::Grads, "1"),
            ("tan(100)", Angle::Grads, "err"),
            ("arcsin(1)", Angle::Grads, "100"),
            ("atan(1)", Angle::Grads, "50"),
            ("arctan2(-1;-1)", Angle::Grads, "-150"),
            ("sin(pi)", Angle::Radians, "0"),
            ("cos(pi/3)", Angle::Radians, "0.5"),
            ("DegToGrad(90)", Angle::Degrees, "100"),
            ("GradToDeg(50)", Angle::Degrees, "45"),
        ] {
            assert_eq!(at(src, a), want, "{} {:?}", src, a);
        }
    }

    /// Каждая встроенная функция хотя бы раз.
    #[test]
    fn every_function() {
        for (src, want) in [
            ("pi mod 3", "0.14159265359"), ("7 MOD 4", "3"), ("2 + 2", "4"), ("(7)mod(4)", "3"),
            ("0.1+0.2-0.3", "0"), ("1e15+1-1e15", "1"),
            ("sec(60)", "2"), ("cosec(30)", "2"), ("sinh(1)", "1.17520119364"), ("cosh(1)", "1.54308063482"),
            ("tanh(1)", "0.761594155956"), ("arccos(0.5)", "60"), ("arctan(1)", "45"), ("arcsec(2)", "60"),
            ("arccosec(2)", "30"), ("arcsinh(sinh(2))", "2"), ("arccosh(cosh(2))", "2"), ("arctanh(0.5)", "0.549306144334"),
            ("hypot(3;4)", "5"), ("ln(exp(3))", "3"), ("log2(8)", "3"), ("log10(1000)", "3"), ("log(3;81)", "4"),
            ("sqr(-3)", "9"), ("fact(5)", "120"), ("timetosec(1;2;3)", "3723"), ("degtorad(180)", "3.14159265359"),
            ("radtodeg(pi)", "180"), ("gradtorad(200)", "3.14159265359"), ("radtograd(pi)", "200"),
            ("dmstodeg(12;30;45)", "12.5125"), ("dmstodeg(-12;30;0)", "-12.5"), ("sum(1;2;3)", "6"), ("sumsq(1;2;3)", "14"),
            ("norm(3;4)", "5"), ("count(5;6;7)", "3"), ("max(-1;-7)", "-1"), ("min(4;2;8)", "2"), ("avg(1;2;6)", "3"),
            ("std(2;4;4;4;5;5;7;9)", "2"), ("stdp(1;2;3)", "1"), ("vart(1;2;3)", "2"), ("varp(2;4)", "1"), ("vars(2;4)", "2"),
            ("abs(-2)", "2"), ("trunc(-2.7)", "-2"), ("int(2.7)", "2"), ("frac(2.75)", "0.75"), ("odd(3)", "1"), ("odd(-4)", "0"),
            ("sign(-5)", "-1"), ("sign(0)", "0"), ("money(1.005)", "1.01"), ("round(2.675;2)", "2.68"), ("round(-1.005;2)", "-1.01"),
            ("round(1234;-2)", "1200"),
            ("floor(-1.5)", "-2"), ("ceil(1.2)", "2"), ("cbrt(27)", "3"), ("root(-32;5)", "-2"), ("root(16;4)", "2"), ("root(-4;2)", "err"),
            ("gcd(12;18;30)", "6"), ("lcm(4;6;10)", "60"), ("gcd(1.5;2)", "err"), ("median(5;1;3)", "3"), ("median(4;1;3;2)", "2.5"),
            ("ncr(49;6)", "13983816"), ("npr(5;2)", "20"), ("ncr(2;5)", "err"), ("vars(1)", "err"), ("nosuch(1)", "err"),
        ] {
            assert_eq!(run(src), want, "{}", src);
        }
        assert_eq!(eval_line("2+2=", Angle::Degrees, 20.0).unwrap().0, "4");
        assert_eq!(run(&"(".repeat(5000)), "err");
    }

    /// Файл из поставки: прямой и обратный пересчёт возвращают число.
    #[test]
    fn bundled_functions() {
        let mut lib = Library::new();
        for file in std::fs::read_dir("udf").unwrap() {
            parse_udf(&String::from_utf8_lossy(&std::fs::read(file.unwrap().path()).unwrap()), &mut lib);
        }
        let run = |s: &str| eval_with(&lib, s, Angle::Degrees, 20.0).unwrap();
        let mut pairs = 0;
        for name in lib.keys() {
            let back = name
                .match_indices("to")
                .map(|(i, _)| std::format!("{}to{}", &name[i + 2..], &name[..i]))
                .find(|b| lib.contains_key(b));
            let Some(back) = back else {
                assert!(["pi", "e"].contains(&name.as_str()), "{}", name);
                continue;
            };
            assert!((run(&std::format!("{}({}(7))", back, name)) - 7.0).abs() < 1e-9, "{}", name);
            pairs += 1;
        }
        assert_eq!(pairs, lib.len() - 2);
        assert!(pairs > 40);
    }
}
