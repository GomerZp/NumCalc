//! Настройки и история в файлах рядом с программой. Не зависит от ОС.

use crate::calc::Angle;
use crate::hotkey::Hotkey;
use crate::lang;
use crate::modes::Mode;
use crate::skins;
use std::{fs, path::PathBuf};

pub const HISTORY_LIMIT: usize = 100;

pub struct Config {
    pub mode: Mode,
    /// последний вид с клавиатурой, для кнопки ▼
    pub last_pad: Mode,
    pub topmost: bool,
    pub save_history: bool,
    pub angle: Angle,
    /// номер в списке шкурок
    pub skin: usize,
    pub hotkey: Hotkey,
    /// None — взять язык Windows
    pub lang: Option<usize>,
    /// заголовок и пункты меню в верхней линии
    pub show_menu: bool,
    pub vat: f64,
    pub line_font: String,
    pub line_pt: i32,
    pub key_font: String,
    pub key_pt: i32,
    pub same_font: bool,
    pub numpad_left: bool,
    /// ширина окна и высота клавиатуры при 96 DPI
    pub width: i32,
    pub pad: i32,
    pub pos: Option<(i32, i32)>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            mode: Mode::Line,
            last_pad: Mode::Simple,
            topmost: true,
            save_history: true,
            angle: Angle::Degrees,
            skin: 0,
            hotkey: Hotkey::NumLock,
            lang: None,
            show_menu: false,
            vat: 20.0,
            line_font: "Consolas".into(),
            line_pt: 14,
            key_font: "Segoe UI".into(),
            key_pt: 11,
            same_font: false,
            numpad_left: false,
            width: 660,
            pad: 195,
            pos: None,
        }
    }
}

fn beside_exe(name: &str) -> Option<PathBuf> {
    Some(std::env::current_exe().ok()?.with_file_name(name))
}

impl Config {
    pub fn load() -> Self {
        let mut c = Config::default();
        let text = beside_exe("numcalc.ini").and_then(|p| fs::read_to_string(p).ok());
        // настройки до версии 0.14 остаются русскими
        c.lang = text.as_ref().map(|_| 0);
        let (mut x, mut y) = (None, None);
        for line in text.unwrap_or_default().lines() {
            let Some((key, value)) = line.split_once('=') else { continue };
            let value = value.trim();
            let on = value == "1";
            match key.trim() {
                "mode" => c.mode = Mode::from_name(value),
                "last_pad" => c.last_pad = Mode::from_name(value),
                "topmost" => c.topmost = on,
                "save_history" => c.save_history = on,
                // до версии 0.7
                "radians" if on => c.angle = Angle::Radians,
                "angle" => {
                    c.angle = match value {
                        "rad" => Angle::Radians,
                        "grad" => Angle::Grads,
                        _ => Angle::Degrees,
                    }
                }
                // до версии 0.11
                "dark" if on => c.skin = skins::index("dark"),
                "skin" => c.skin = skins::index(value),
                "lang" => c.lang = lang::index(value),
                "hotkey" => c.hotkey = Hotkey::from_name(value),
                "show_menu" => c.show_menu = on,
                "vat" => c.vat = value.parse().unwrap_or(c.vat),
                "line_font" => c.line_font = value.into(),
                "line_pt" => c.line_pt = value.parse().unwrap_or(c.line_pt).clamp(8, 28),
                "key_font" => c.key_font = value.into(),
                "key_pt" => c.key_pt = value.parse().unwrap_or(c.key_pt).clamp(8, 28),
                "same_font" => c.same_font = on,
                "numpad_left" => c.numpad_left = on,
                "width" => c.width = value.parse().unwrap_or(c.width).clamp(660, 4000),
                "pad" => c.pad = value.parse().unwrap_or(c.pad).clamp(195, 3000),
                "x" => x = value.parse().ok(),
                "y" => y = value.parse().ok(),
                _ => {}
            }
        }
        c.pos = x.zip(y);
        c
    }

    pub fn save(&self) {
        let mut text = format!(
            "mode={}\nlast_pad={}\ntopmost={}\nsave_history={}\nangle={}\nskin={}\nvat={}\n",
            self.mode.name(),
            self.last_pad.name(),
            self.topmost as u8,
            self.save_history as u8,
            match self.angle {
                Angle::Degrees => "deg",
                Angle::Radians => "rad",
                Angle::Grads => "grad",
            },
            skins::SKINS[self.skin].name,
            self.vat
        );
        text += &format!(
            "line_font={}\nline_pt={}\nkey_font={}\nkey_pt={}\nsame_font={}\nnumpad_left={}\nwidth={}\npad={}\n",
            self.line_font, self.line_pt, self.key_font, self.key_pt,
            self.same_font as u8, self.numpad_left as u8, self.width, self.pad
        );
        text += &format!("show_menu={}\nhotkey={}\n", self.show_menu as u8, self.hotkey.name());
        if let Some(l) = self.lang {
            text += &format!("lang={}\n", lang::LANGS[l].0);
        }
        if let Some((x, y)) = self.pos {
            text += &format!("x={}\ny={}\n", x, y);
        }
        if let Some(p) = beside_exe("numcalc.ini") {
            let _ = fs::write(p, text);
        }
    }
}

/// Все файлы .udf рядом с программой, в порядке имён.
pub fn load_library() -> crate::calc::Library {
    let mut lib = crate::calc::Library::new();
    let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from)) else { return lib };
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().map_or(false, |x| x.eq_ignore_ascii_case("udf")))
        .collect();
    files.sort();
    for file in files {
        // имена и формулы латиницей, поэтому кодировка комментариев не важна
        if let Ok(bytes) = fs::read(file) {
            crate::calc::parse_udf(&String::from_utf8_lossy(&bytes), &mut lib);
        }
    }
    lib
}

fn existing_materials() -> Option<PathBuf> {
    crate::shop::MATERIALS_FILES.iter().filter_map(|f| beside_exe(f)).find(|p| p.exists())
}

/// Содержимое файла материалов, если он есть.
pub fn load_materials() -> Option<String> {
    let bytes = fs::read(existing_materials()?).ok()?;
    Some(crate::shop::decode(&bytes))
}

/// Путь к файлу материалов; если файла ещё нет, создаёт его с исходным списком.
pub fn materials_file() -> Option<PathBuf> {
    if let Some(path) = existing_materials() {
        return Some(path);
    }
    let path = beside_exe(crate::shop::MATERIALS_FILES[lang::current()])?;
    fs::write(&path, format!("\u{feff}{}", crate::shop::materials_text().replace('\n', "\r\n"))).ok()?;
    Some(path)
}

/// Строки «выражение<TAB>результат», старые сверху.
pub fn load_history() -> Vec<(String, String)> {
    let text = beside_exe("numcalc_history.txt").and_then(|p| fs::read_to_string(p).ok());
    let mut all: Vec<(String, String)> = text
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.split_once('\t'))
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect();
    let extra = all.len().saturating_sub(HISTORY_LIMIT);
    all.drain(..extra);
    all
}

/// Пустой список удаляет файл.
pub fn save_history(history: &[(String, String)]) {
    let Some(p) = beside_exe("numcalc_history.txt") else { return };
    if history.is_empty() {
        let _ = fs::remove_file(p);
    } else {
        let text: String = history.iter().map(|(a, b)| format!("{}\t{}\n", a, b)).collect();
        let _ = fs::write(p, text);
    }
}
