//! Виды калькулятора и их клавиатуры. Не зависит от ОС.

use crate::forms::{self, Op};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Line,
    Simple,
    Economic,
    Programmer,
    Scientific,
    Machine,
    Converter,
    Dates,
    Statistics,
}

pub const ALL: [(Mode, &str, &str); 9] = [
    (Mode::Line, "line", "Линия"),
    (Mode::Simple, "simple", "Простой"),
    (Mode::Economic, "economic", "Экономический"),
    (Mode::Programmer, "programmer", "Программистский"),
    (Mode::Scientific, "scientific", "Научный"),
    (Mode::Machine, "machine", "Станочный"),
    (Mode::Converter, "converter", "Конвертер единиц"),
    (Mode::Dates, "dates", "Даты и время"),
    (Mode::Statistics, "statistics", "Статистический"),
];

#[derive(Clone, Copy)]
pub enum Key {
    /// вставить в позицию курсора
    Ins(&'static str),
    /// обернуть всё выражение: префикс + выражение + ")"
    Wrap(&'static str),
    Clear,
    Back,
    Equals,
    MemClear,
    MemRead,
    MemAdd,
    MemSub,
}

use Key::*;

type Keys = &'static [(&'static str, Key)];

/// Цифровой блок, 4 столбца.
const NUMPAD: Keys = &[
    ("C", Clear), ("←", Back), ("%", Ins("%")), ("÷", Ins("/")),
    ("7", Ins("7")), ("8", Ins("8")), ("9", Ins("9")), ("×", Ins("*")),
    ("4", Ins("4")), ("5", Ins("5")), ("6", Ins("6")), ("−", Ins("-")),
    ("1", Ins("1")), ("2", Ins("2")), ("3", Ins("3")), ("+", Ins("+")),
    ("0", Ins("0")), ("00", Ins("00")), (",", Ins(",")), ("=", Equals),
];

/// В формах нужно двоеточие для времени.
const FORM_NUMPAD: Keys = &[
    ("C", Clear), ("←", Back), (":", Ins(":")), ("÷", Ins("/")),
    ("7", Ins("7")), ("8", Ins("8")), ("9", Ins("9")), ("×", Ins("*")),
    ("4", Ins("4")), ("5", Ins("5")), ("6", Ins("6")), ("−", Ins("-")),
    ("1", Ins("1")), ("2", Ins("2")), ("3", Ins("3")), ("+", Ins("+")),
    ("0", Ins("0")), ("00", Ins("00")), (",", Ins(",")), ("=", Equals),
];

/// Числа в списке разделяет ";".
const LIST_NUMPAD: Keys = &[
    ("C", Clear), ("←", Back), (";", Ins("; ")), ("÷", Ins("/")),
    ("7", Ins("7")), ("8", Ins("8")), ("9", Ins("9")), ("×", Ins("*")),
    ("4", Ins("4")), ("5", Ins("5")), ("6", Ins("6")), ("−", Ins("-")),
    ("1", Ins("1")), ("2", Ins("2")), ("3", Ins("3")), ("+", Ins("+")),
    ("0", Ins("0")), ("00", Ins("00")), (",", Ins(",")), ("=", Equals),
];

const PROG_NUMPAD: Keys = &[
    ("AC", Clear), ("←", Back), ("(", Ins("(")), (")", Ins(")")),
    ("7", Ins("7")), ("8", Ins("8")), ("9", Ins("9")), ("÷", Ins("/")),
    ("4", Ins("4")), ("5", Ins("5")), ("6", Ins("6")), ("×", Ins("*")),
    ("1", Ins("1")), ("2", Ins("2")), ("3", Ins("3")), ("−", Ins("-")),
    ("0", Ins("0")), ("MOD", Ins(" mod ")), ("=", Equals), ("+", Ins("+")),
];

const ECONOMIC: Keys = &[
    ("MC", MemClear), ("+ НДС", Wrap("vat(")),
    ("MR", MemRead), ("− НДС", Wrap("novat(")),
    ("M+", MemAdd), ("в т.ч. НДС", Wrap("vatin(")),
    ("M−", MemSub), ("0,00", Wrap("money(")),
    ("(", Ins("(")), (")", Ins(")")),
];

const PROGRAMMER: Keys = &[
    ("A", Ins("A")), ("B", Ins("B")), ("C", Ins("C")),
    ("D", Ins("D")), ("E", Ins("E")), ("F", Ins("F")),
    ("AND", Ins(" and ")), ("OR", Ins(" or ")), ("XOR", Ins(" xor ")),
    ("NOT", Ins("not ")), ("<<", Ins(" << ")), (">>", Ins(" >> ")),
    ("0x", Ins("0x")), ("0b", Ins("0b")), ("0o", Ins("0o")),
];

const SCIENTIFIC: Keys = &[
    ("sin", Ins("sin(")), ("asin", Ins("asin(")), ("x²", Ins("^2")), ("(", Ins("(")),
    ("cos", Ins("cos(")), ("acos", Ins("acos(")), ("xʸ", Ins("^")), (")", Ins(")")),
    ("tan", Ins("tan(")), ("atan", Ins("atan(")), ("√", Ins("sqrt(")), ("mod", Ins(" mod ")),
    ("ln", Ins("ln(")), ("log", Ins("log(")), ("n!", Ins("!")), ("10ˣ", Ins("10^")),
    ("π", Ins("pi")), ("e", Ins("e")), ("1/x", Wrap("1/(")), ("eˣ", Ins("e^")),
];

pub const NUMPAD_COLS: usize = 4;
pub const PAD_ROWS: usize = 5;

impl Mode {
    pub fn name(self) -> &'static str {
        ALL.iter().find(|m| m.0 == self).map_or("line", |m| m.1)
    }

    pub fn from_name(s: &str) -> Mode {
        ALL.iter().find(|m| m.1 == s).map_or(Mode::Line, |m| m.0)
    }

    pub fn numpad(self) -> Keys {
        match self {
            Mode::Line => &[],
            Mode::Programmer => PROG_NUMPAD,
            Mode::Machine | Mode::Converter | Mode::Dates => FORM_NUMPAD,
            Mode::Statistics => LIST_NUMPAD,
            _ => NUMPAD,
        }
    }

    /// Дополнительные клавиши: число столбцов и сами клавиши.
    pub fn extra(self) -> (usize, Keys) {
        match self {
            Mode::Economic => (2, ECONOMIC),
            Mode::Programmer => (3, PROGRAMMER),
            Mode::Scientific => (4, SCIENTIFIC),
            _ => (0, &[]),
        }
    }

    pub fn ops(self) -> &'static [Op] {
        match self {
            Mode::Machine => forms::MACHINE,
            Mode::Converter => forms::CONVERTER,
            Mode::Dates => forms::DATES,
            Mode::Statistics => crate::stats::STATISTICS,
            _ => &[],
        }
    }
}
