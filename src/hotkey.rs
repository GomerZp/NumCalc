//! Распознавание клавиши вызова. Не зависит от ОС.

/// Чем вызывать калькулятор.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hotkey {
    NumLock,
    DoubleNumLock,
    ScrollLock,
}

/// Клавиша, имя в ini, подпись.
pub const HOTKEYS: [(Hotkey, &str, &str); 3] = [
    (Hotkey::NumLock, "numlock", "NumLock"),
    (Hotkey::DoubleNumLock, "double_numlock", "Двойной NumLock"),
    (Hotkey::ScrollLock, "scroll_lock", "Scroll Lock"),
];

impl Hotkey {
    pub fn title(self) -> &'static str {
        HOTKEYS.iter().find(|k| k.0 == self).map_or("", |k| k.2)
    }

    pub fn from_name(name: &str) -> Hotkey {
        HOTKEYS.iter().find(|k| k.1 == name).map_or(Hotkey::NumLock, |k| k.0)
    }

    pub fn name(self) -> &'static str {
        HOTKEYS.iter().find(|k| k.0 == self).map_or("", |k| k.1)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum Pressed {
    NumLock,
    ScrollLock,
    Other,
}

/// Что делать с нажатием.
#[derive(Debug, PartialEq, Default)]
pub struct Reaction {
    /// показать или спрятать окно
    pub call: bool,
    /// не отдавать клавишу другим программам
    pub swallow: bool,
    /// NumLock отпущен: вернуть его во включённое состояние
    pub restore: bool,
}

pub struct Detector {
    hotkey: Hotkey,
    held: bool,
    first: Option<u32>,
    second: bool,
}

impl Detector {
    pub const fn new(hotkey: Hotkey) -> Self {
        Detector { hotkey, held: false, first: None, second: false }
    }

    /// time — миллисекунды, double — наибольший промежуток двойного нажатия.
    pub fn key(&mut self, key: Pressed, down: bool, time: u32, double: u32) -> Reaction {
        let wanted = if self.hotkey == Hotkey::ScrollLock { Pressed::ScrollLock } else { Pressed::NumLock };
        // NumLock нельзя глотать: Windows всё равно переключит цифровой блок на стрелки,
        // хотя сообщит, что NumLock включён. Пропускаем и после отпускания возвращаем.
        let restore = key == Pressed::NumLock && !down;
        if key != wanted {
            // другая клавиша между двумя нажатиями — это не двойное
            if down {
                self.first = None;
            }
            return Reaction { restore, ..Reaction::default() };
        }
        // удержание присылает повторные нажатия
        let fresh = down && !self.held;
        self.held = down;
        if self.hotkey != Hotkey::DoubleNumLock {
            return Reaction { call: fresh, swallow: key == Pressed::ScrollLock, restore };
        }
        if fresh {
            self.second = self.first.map_or(false, |t| time.wrapping_sub(t) <= double);
            self.first = if self.second { None } else { Some(time) };
        }
        let call = !down && self.second;
        self.second &= down;
        Reaction { call, swallow: false, restore }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Pressed::*;

    /// Нажатия (клавиша, вниз ли, время) → сколько вызовов и сколько проглочено.
    fn play(hotkey: Hotkey, keys: &[(Pressed, bool, u32)]) -> (usize, usize) {
        let mut d = Detector::new(hotkey);
        keys.iter().fold((0, 0), |(c, s), &(k, down, t)| {
            let r = d.key(k, down, t, 500);
            (c + r.call as usize, s + r.swallow as usize)
        })
    }

    #[test]
    fn single() {
        for (hotkey, key, other) in [(Hotkey::NumLock, NumLock, ScrollLock), (Hotkey::ScrollLock, ScrollLock, NumLock)] {
            // глотаем только Scroll Lock
            let own = if key == ScrollLock { 1 } else { 0 };
            assert_eq!(play(hotkey, &[(key, true, 0), (key, false, 50)]), (1, 2 * own));
            // удержание — один вызов
            assert_eq!(play(hotkey, &[(key, true, 0), (key, true, 500), (key, true, 530), (key, false, 550)]), (1, 4 * own));
            assert_eq!(play(hotkey, &[(key, true, 0), (key, false, 50), (key, true, 100), (key, false, 150)]), (2, 4 * own));
            assert_eq!(play(hotkey, &[(other, true, 0), (other, false, 50), (Other, true, 60)]), (0, 0));
        }
    }

    #[test]
    fn double() {
        let taps = |times: &[u32]| {
            let keys: Vec<_> = times.iter().flat_map(|&t| [(NumLock, true, t), (NumLock, false, t.wrapping_add(40))]).collect();
            play(Hotkey::DoubleNumLock, &keys).0
        };
        assert_eq!(taps(&[0]), 0);
        assert_eq!(taps(&[0, 200]), 1);
        assert_eq!(taps(&[0, 900]), 0);
        // медленное, потом быстрое
        assert_eq!(taps(&[0, 900, 1100]), 1);
        // три подряд — один вызов, четыре — два
        assert_eq!(taps(&[0, 200, 400]), 1);
        assert_eq!(taps(&[0, 200, 400, 600]), 2);
        // счётчик времени Windows переполняется каждые 49 дней
        assert_eq!(taps(&[u32::MAX - 100, 100]), 1);
        assert_eq!(play(Hotkey::DoubleNumLock, &[(NumLock, true, 0), (NumLock, true, 300), (NumLock, true, 330), (NumLock, false, 360)]), (0, 0));
        assert_eq!(
            play(Hotkey::DoubleNumLock, &[(NumLock, true, 0), (NumLock, false, 40), (Other, true, 100), (Other, false, 120), (NumLock, true, 200), (NumLock, false, 240)]),
            (0, 0)
        );
    }

    #[test]
    fn numlock_is_passed_and_restored() {
        for (hotkey, _, _) in HOTKEYS {
            let mut d = Detector::new(hotkey);
            for (down, t) in [(true, 0), (true, 30), (false, 40), (true, 200), (false, 240)] {
                let r = d.key(NumLock, down, t, 500);
                assert!(!r.swallow, "{:?}", hotkey);
                assert_eq!(r.restore, !down, "{:?}", hotkey);
            }
            assert_eq!(d.key(Other, false, 300, 500), Reaction::default());
        }
    }

    #[test]
    fn names() {
        for k in HOTKEYS {
            assert_eq!(Hotkey::from_name(k.0.name()), k.0);
        }
        assert_eq!(Hotkey::from_name(""), Hotkey::NumLock);
    }
}
