//! Языки интерфейса. Русский текст в коде служит ключом перевода. Не зависит от ОС.

use std::fmt::Display;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Код в ini, название в меню. Порядок тот же, что в столбцах таблицы.
pub const LANGS: [(&str, &str); 4] = [("ru", "Русский"), ("uk", "Українська"), ("en", "English"), ("pl", "Polski")];

const HELP: [&str; 4] =
    [include_str!("help.txt"), include_str!("help_uk.txt"), include_str!("help_en.txt"), include_str!("help_pl.txt")];

static CURRENT: AtomicUsize = AtomicUsize::new(0);

pub fn set(lang: usize) {
    CURRENT.store(lang.min(LANGS.len() - 1), Ordering::Relaxed);
}

pub fn current() -> usize {
    CURRENT.load(Ordering::Relaxed)
}

pub fn index(code: &str) -> Option<usize> {
    LANGS.iter().position(|l| l.0 == code)
}

/// Язык по коду языка Windows; незнакомый — английский.
pub fn from_windows(langid: u16) -> usize {
    match langid & 0x3FF {
        0x19 => 0,
        0x22 => 1,
        0x15 => 3,
        _ => 2,
    }
}

pub fn help() -> &'static str {
    HELP[current()]
}

/// Перевод; незнакомый текст (число, имя материала) возвращается как есть.
pub fn tr(text: &str) -> &str {
    let lang = current();
    if lang == 0 {
        return text;
    }
    TABLE.iter().find(|row| row[0] == text).map_or(text, |row| row[lang])
}

/// Подставляет значения вместо {} по порядку.
pub fn fill(text: &str, args: &[&dyn Display]) -> String {
    let mut out = String::new();
    for (i, part) in tr(text).split("{}").enumerate() {
        if i > 0 {
            if let Some(a) = args.get(i - 1) {
                out += &a.to_string();
            }
        }
        out += part;
    }
    out
}

/// Как format!, но с переводом; понимает только {}.
#[macro_export]
macro_rules! t {
    ($text:literal $(, $arg:expr)* $(,)?) => { $crate::lang::fill($text, &[$(&$arg as &dyn std::fmt::Display),*]) };
}

/// Русский, украинский, английский, польский.
const TABLE: &[[&str; 4]] = &[
    // виды
    ["Линия", "Лінія", "Line", "Linia"],
    ["Простой", "Простий", "Simple", "Prosty"],
    ["Экономический", "Економічний", "Business", "Ekonomiczny"],
    ["Программистский", "Програмістський", "Programmer", "Programisty"],
    ["Научный", "Науковий", "Scientific", "Naukowy"],
    ["Станочный", "Верстатний", "Machining", "Obróbka"],
    ["Конвертер единиц", "Конвертер одиниць", "Unit converter", "Przelicznik jednostek"],
    ["Даты и время", "Дати й час", "Dates and time", "Daty i czas"],
    ["Статистический", "Статистичний", "Statistics", "Statystyka"],
    // меню и сообщения
    ["Настройки", "Налаштування", "Settings", "Ustawienia"],
    ["Справка", "Довідка", "Help", "Pomoc"],
    ["Показывать заголовок и меню", "Показувати заголовок і меню", "Show title and menu", "Pokaż tytuł i menu"],
    ["Шкурка", "Шкірка", "Skin", "Skórka"],
    ["Клавиша вызова", "Клавіша виклику", "Hotkey", "Klawisz wywołania"],
    ["Двойной NumLock", "Подвійний NumLock", "Double NumLock", "Podwójny NumLock"],
    ["Шрифты", "Шрифти", "Fonts", "Czcionki"],
    ["Шрифт строки…", "Шрифт рядка…", "Line font…", "Czcionka wiersza…"],
    ["Шрифт клавиш…", "Шрифт клавіш…", "Key font…", "Czcionka klawiszy…"],
    ["Шрифт клавиш (как у строки)", "Шрифт клавіш (як у рядка)", "Key font (same as line)", "Czcionka klawiszy (jak wiersza)"],
    ["Одинаковые шрифты", "Однакові шрифти", "Same font for both", "Jednakowe czcionki"],
    ["Цифровой блок", "Цифровий блок", "Number pad", "Blok numeryczny"],
    ["Слева", "Ліворуч", "Left", "Po lewej"],
    ["Справа", "Праворуч", "Right", "Po prawej"],
    ["Углы", "Кути", "Angles", "Kąty"],
    ["Градусы (круг 360)", "Градуси (коло 360)", "Degrees (circle 360)", "Stopnie (okrąg 360)"],
    ["Радианы (круг 2π)", "Радіани (коло 2π)", "Radians (circle 2π)", "Radiany (okrąg 2π)"],
    ["Грады (круг 400)", "Гради (коло 400)", "Gradians (circle 400)", "Grady (okrąg 400)"],
    ["Поверх всех окон", "Поверх усіх вікон", "Always on top", "Zawsze na wierzchu"],
    ["Запускать вместе с Windows", "Запускати разом із Windows", "Start with Windows", "Uruchamiaj z Windows"],
    ["Сохранять историю", "Зберігати історію", "Save history", "Zapisuj historię"],
    ["Очистить историю", "Очистити історію", "Clear history", "Wyczyść historię"],
    ["Клавиши и функции", "Клавіші та функції", "Keys and functions", "Klawisze i funkcje"],
    ["О программе", "Про програму", "About", "O programie"],
    ["Выход из программы", "Вихід із програми", "Exit", "Zakończ program"],
    ["Открыть", "Відкрити", "Open", "Otwórz"],
    ["Выход", "Вихід", "Exit", "Zakończ"],
    ["История пуста", "Історія порожня", "History is empty", "Historia jest pusta"],
    ["Добавить или изменить…", "Додати або змінити…", "Add or edit…", "Dodaj lub zmień…"],
    ["Проверьте значения", "Перевірте значення", "Check the values", "Sprawdź wartości"],
    ["\r\n… ещё {}, Ctrl+Enter — копировать все", "\r\n… ще {}, Ctrl+Enter — копіювати всі", "\r\n… {} more, Ctrl+Enter copies all", "\r\n… jeszcze {}, Ctrl+Enter: całość"],
    ["Справка NumCalc", "Довідка NumCalc", "NumCalc help", "Pomoc NumCalc"],
    ["Не удалось открыть файл справки", "Не вдалося відкрити файл довідки", "Could not open the help file", "Nie udało się otworzyć pliku pomocy"],
    ["Материалы", "Матеріали", "Materials", "Materiały"],
    [
        "Не удалось открыть список. Возможно, в папку программы нельзя записывать файлы.",
        "Не вдалося відкрити список. Можливо, у папку програми не можна записувати файли.",
        "Could not open the list. The program folder may be read-only.",
        "Nie udało się otworzyć listy. Możliwe, że w folderze programu nie można zapisywać plików.",
    ],
    [
        "NumCalc {}\nКалькулятор выражений\nКлавиша вызова: {}\nФункций и констант из .udf: {}",
        "NumCalc {}\nКалькулятор виразів\nКлавіша виклику: {}\nФункцій і констант із .udf: {}",
        "NumCalc {}\nExpression calculator\nHotkey: {}\nFunctions and constants from .udf: {}",
        "NumCalc {}\nKalkulator wyrażeń\nKlawisz wywołania: {}\nFunkcji i stałych z .udf: {}",
    ],
    ["Не удалось перехватить клавишу вызова", "Не вдалося перехопити клавішу виклику", "Could not capture the hotkey", "Nie udało się przechwycić klawisza wywołania"],
    ["очистить", "очистити", "clear", "wyczyść"],
    // шкурки
    ["Светлая", "Світла", "Light", "Jasna"],
    ["Тёмная", "Темна", "Dark", "Ciemna"],
    ["Классика", "Класика", "Classic", "Klasyczna"],
    ["Стекло", "Скло", "Glass", "Szkło"],
    ["Полночь", "Північ", "Midnight", "Północ"],
    ["Ретро с ЖК", "Ретро з РК", "Retro LCD", "Retro LCD"],
    ["Терминал", "Термінал", "Terminal", "Terminal"],
    ["Песок", "Пісок", "Sand", "Piasek"],
    ["Мята", "М'ята", "Mint", "Mięta"],
    ["Цех", "Цех", "Workshop", "Warsztat"],
    // клавиши
    ["+ НДС", "+ ПДВ", "+ VAT", "+ VAT"],
    ["− НДС", "− ПДВ", "− VAT", "− VAT"],
    ["в т.ч. НДС", "у т.ч. ПДВ", "VAT incl.", "w tym VAT"],
    // станочный: вкладки
    ["Обороты", "Оберти", "RPM", "Obroty"],
    ["Скорость", "Швидкість", "Speed", "Prędkość"],
    ["Подача", "Подача", "Feed", "Posuw"],
    ["Резьба", "Різьба", "Thread", "Gwint"],
    ["Съём", "Знімання", "Removal", "Wydajność"],
    ["Треугольник", "Трикутник", "Triangle", "Trójkąt"],
    ["Отверстия", "Отвори", "Holes", "Otwory"],
    ["Конус", "Конус", "Taper", "Stożek"],
    ["Время", "Час", "Time", "Czas"],
    ["Сверление", "Свердління", "Drilling", "Wiercenie"],
    ["Шерохов.", "Шорстк.", "Roughness", "Chropow."],
    ["Допуски", "Допуски", "Fits", "Tolerancje"],
    ["Шар. фреза", "Кул. фреза", "Ball mill", "Frez kulisty"],
    ["Винтовая", "Гвинтова", "Helix", "Śrubowa"],
    ["Вес", "Вага", "Weight", "Masa"],
    ["Твёрдость", "Твердість", "Hardness", "Twardość"],
    // станочный: поля
    ["Диаметр D, мм", "Діаметр D, мм", "Diameter D, mm", "Średnica D, mm"],
    ["Диаметр d, мм", "Діаметр d, мм", "Diameter d, mm", "Średnica d, mm"],
    ["Диаметр M, мм", "Діаметр M, мм", "Diameter M, mm", "Średnica M, mm"],
    ["Скорость Vc, м/мин", "Швидкість Vc, м/хв", "Speed Vc, m/min", "Prędkość Vc, m/min"],
    ["Обороты n, об/мин", "Оберти n, об/хв", "Speed n, rpm", "Obroty n, obr/min"],
    ["Обороты n", "Оберти n", "Speed n, rpm", "Obroty n"],
    ["Число зубьев z", "Число зубів z", "Teeth z", "Liczba ostrzy z"],
    ["Подача на зуб fz, мм", "Подача на зуб fz, мм", "Feed/tooth fz, mm", "Posuw/ostrze fz, mm"],
    ["Шаг P, мм", "Крок P, мм", "Pitch P, mm", "Skok P, mm"],
    ["Глубина ap, мм", "Глибина ap, мм", "Depth ap, mm", "Głębokość ap, mm"],
    ["Ширина ae, мм", "Ширина ae, мм", "Width ae, mm", "Szerokość ae, mm"],
    ["Подача F, мм/мин", "Подача F, мм/хв", "Feed F, mm/min", "Posuw F, mm/min"],
    ["Катет a", "Катет a", "Leg a", "Przyprostokątna a"],
    ["Катет b", "Катет b", "Leg b", "Przyprostokątna b"],
    ["Окружность D, мм", "Коло D, мм", "Bolt circle D, mm", "Okrąg D, mm"],
    ["Число отверстий", "Число отворів", "Number of holes", "Liczba otworów"],
    ["Угол первого, °", "Кут першого, °", "First hole angle, °", "Kąt pierwszego, °"],
    ["Центр X", "Центр X", "Center X", "Środek X"],
    ["Центр Y", "Центр Y", "Center Y", "Środek Y"],
    ["Длина L, мм", "Довжина L, мм", "Length L, mm", "Długość L, mm"],
    ["Длина прохода, мм", "Довжина проходу, мм", "Pass length, mm", "Długość przejścia, mm"],
    ["Число проходов", "Число проходів", "Number of passes", "Liczba przejść"],
    ["Холостой ход, с", "Холостий хід, с", "Idle per pass, s", "Ruch jałowy, s"],
    ["Сверло D, мм", "Свердло D, мм", "Drill D, mm", "Wiertło D, mm"],
    ["Глубина, мм", "Глибина, мм", "Depth, mm", "Głębokość, mm"],
    ["Угол при вершине, °", "Кут при вершині, °", "Point angle, °", "Kąt wierzchołk., °"],
    ["Перебег, мм", "Перебіг, мм", "Overtravel, mm", "Wybieg, mm"],
    ["Подача на оборот, мм", "Подача на оберт, мм", "Feed per rev, mm", "Posuw na obrót, mm"],
    ["Радиус вершины, мм", "Радіус вершини, мм", "Nose radius, mm", "Promień naroża, mm"],
    ["Размер и поле", "Розмір і поле", "Size and class", "Wymiar i pole"],
    ["Фреза D, мм", "Фреза D, мм", "Cutter D, mm", "Frez D, mm"],
    ["Фреза d, мм", "Фреза d, мм", "Cutter d, mm", "Frez d, mm"],
    ["Гребешок или шаг", "Гребінець або крок", "Scallop or step", "Grzebień lub krok"],
    ["Что введено", "Що введено", "Value is", "Co podano"],
    ["гребешок, мкм", "гребінець, мкм", "scallop, µm", "grzebień, µm"],
    ["шаг, мм", "крок, мм", "step, mm", "krok, mm"],
    ["Обработка", "Обробка", "Machining side", "Obróbka strony"],
    ["внутри", "всередині", "inside", "wewnątrz"],
    ["снаружи", "зовні", "outside", "na zewnątrz"],
    ["Шаг витка P, мм", "Крок витка P, мм", "Pitch per turn P, mm", "Skok zwoju P, mm"],
    ["Материал", "Матеріал", "Material", "Materiał"],
    ["Форма", "Форма", "Shape", "Kształt"],
    ["круг", "круг", "round bar", "pręt okrągły"],
    ["плита", "плита", "plate", "płyta"],
    ["труба", "труба", "tube", "rura"],
    ["шестигранник", "шестигранник", "hex bar", "pręt sześciokątny"],
    ["D, A или S, мм", "D, A або S, мм", "D, A or S, mm", "D, A lub S, mm"],
    ["B или стенка, мм", "B або стінка, мм", "B or wall, mm", "B lub ścianka, mm"],
    ["Количество, шт", "Кількість, шт", "Quantity", "Liczba sztuk"],
    ["ввести число", "ввести число", "enter a number", "wpisz liczbę"],
    ["Число", "Число", "Number", "Liczba"],
    ["Шкала", "Шкала", "Scale", "Skala"],
    // станочный: результаты
    ["n = {} об/мин", "n = {} об/хв", "n = {} rpm", "n = {} obr/min"],
    ["Vc = {} м/мин", "Vc = {} м/хв", "Vc = {} m/min", "Vc = {} m/min"],
    ["F = {} мм/мин\r\nна оборот {} мм", "F = {} мм/хв\r\nна оберт {} мм", "F = {} mm/min\r\nper rev {} mm", "F = {} mm/min\r\nna obrót {} mm"],
    [
        "Сверло под метчик: {} мм\r\nВнутр. диаметр гайки: {} мм\r\nПодача F = {} мм/мин",
        "Свердло під мітчик: {} мм\r\nВнутр. діаметр гайки: {} мм\r\nПодача F = {} мм/хв",
        "Tap drill: {} mm\r\nNut minor diameter: {} mm\r\nFeed F = {} mm/min",
        "Wiertło pod gwintownik: {} mm\r\nŚr. wewn. nakrętki: {} mm\r\nPosuw F = {} mm/min",
    ],
    ["Q = {} см³/мин", "Q = {} см³/хв", "Q = {} cm³/min", "Q = {} cm³/min"],
    ["c = {}\r\nугол A = {}°\r\nугол B = {}°", "c = {}\r\nкут A = {}°\r\nкут B = {}°", "c = {}\r\nangle A = {}°\r\nangle B = {}°", "c = {}\r\nkąt A = {}°\r\nkąt B = {}°"],
    [
        "Конусность 1:{}\r\nУгол уклона: {}°\r\nПолный угол: {}°",
        "Конусність 1:{}\r\nКут ухилу: {}°\r\nПовний кут: {}°",
        "Taper 1:{}\r\nHalf angle: {}°\r\nIncluded angle: {}°",
        "Zbieżność 1:{}\r\nKąt pochylenia: {}°\r\nPełny kąt: {}°",
    ],
    [
        "Всего: {}\r\nВ минутах: {}\r\nРезание за проход: {} с",
        "Усього: {}\r\nУ хвилинах: {}\r\nРізання за прохід: {} с",
        "Total: {}\r\nIn minutes: {}\r\nCutting per pass: {} s",
        "Razem: {}\r\nW minutach: {}\r\nSkrawanie na przejście: {} s",
    ],
    ["Конус сверла: {} мм\r\nГлубина по вершине: {} мм", "Конус свердла: {} мм\r\nГлибина по вершині: {} мм", "Drill point: {} mm\r\nDepth to tip: {} mm", "Stożek wiertła: {} mm\r\nGłębokość do wierzchołka: {} mm"],
    [
        "Rz ≈ {} мкм\r\nRa ≈ {} мкм\r\n(расчётные, без вибраций)",
        "Rz ≈ {} мкм\r\nRa ≈ {} мкм\r\n(розрахункові, без вібрацій)",
        "Rz ≈ {} µm\r\nRa ≈ {} µm\r\n(theoretical, no vibration)",
        "Rz ≈ {} µm\r\nRa ≈ {} µm\r\n(teoretyczne, bez drgań)",
    ],
    ["Отв.", "Отв.", "Hole", "Otwór"],
    ["Вал", "Вал", "Shaft", "Wałek"],
    ["  {} … {}, середина {}", "  {} … {}, середина {}", "  {} … {}, middle {}", "  {} … {}, środek {}"],
    ["Зазор: {} … {}", "Зазор: {} … {}", "Clearance: {} … {}", "Luz: {} … {}"],
    ["Натяг: {} … {}", "Натяг: {} … {}", "Interference: {} … {}", "Wcisk: {} … {}"],
    ["Зазор до {}, натяг до {}", "Зазор до {}, натяг до {}", "Clearance ≤ {}, interf. ≤ {}", "Luz do {}, wcisk do {}"],
    [
        "Шаг между проходами: {} мм\r\nВысота гребешка: {} мкм\r\nРабочий диаметр: {} мм\r\nn = {} об/мин",
        "Крок між проходами: {} мм\r\nВисота гребінця: {} мкм\r\nРобочий діаметр: {} мм\r\nn = {} об/хв",
        "Stepover: {} mm\r\nScallop height: {} µm\r\nEffective diameter: {} mm\r\nn = {} rpm",
        "Krok między przejściami: {} mm\r\nWysokość grzebienia: {} µm\r\nŚrednica robocza: {} mm\r\nn = {} obr/min",
    ],
    [
        "Подача центра фрезы: {} мм/мин\r\nРадиус траектории: {} мм\r\nУгол врезания: {}°\r\nВремя витка: {} с",
        "Подача центра фрези: {} мм/хв\r\nРадіус траєкторії: {} мм\r\nКут врізання: {}°\r\nЧас витка: {} с",
        "Cutter center feed: {} mm/min\r\nPath radius: {} mm\r\nRamp angle: {}°\r\nTime per turn: {} s",
        "Posuw środka frezu: {} mm/min\r\nPromień toru: {} mm\r\nKąt zagłębiania: {}°\r\nCzas zwoju: {} s",
    ],
    [
        "Вес одной: {} кг\r\nВсего: {} кг\r\nОбъём одной: {} см³\r\nПлотность: {} г/см³",
        "Вага однієї: {} кг\r\nУсього: {} кг\r\nОб'єм однієї: {} см³\r\nГустина: {} г/см³",
        "Weight each: {} kg\r\nTotal: {} kg\r\nVolume each: {} cm³\r\nDensity: {} g/cm³",
        "Masa sztuki: {} kg\r\nRazem: {} kg\r\nObjętość sztuki: {} cm³\r\nGęstość: {} g/cm³",
    ],
    [
        "Для материала не указана твёрдость.\r\nДопишите HB в списке материалов.",
        "Для матеріалу не вказано твердість.\r\nДопишіть HB у списку матеріалів.",
        "No hardness given for this material.\r\nAdd HB in the materials list.",
        "Nie podano twardości materiału.\r\nDopisz HB na liście materiałów.",
    ],
    [
        "HB {} (из списка)\r\nПеревод в HRC и HV\r\nверен только для сталей",
        "HB {} (зі списку)\r\nПереведення в HRC і HV\r\nправильне лише для сталей",
        "HB {} (from the list)\r\nHRC and HV conversion\r\nis valid for steels only",
        "HB {} (z listy)\r\nPrzeliczenie na HRC i HV\r\ndotyczy tylko stali",
    ],
    ["Из списка материалов\r\n", "Зі списку матеріалів\r\n", "From the materials list\r\n", "Z listy materiałów\r\n"],
    [
        "{}HRC {}\r\nHB {}\r\nHV {}\r\nПрочность ≈ {} МПа\r\n(примерно, для сталей)",
        "{}HRC {}\r\nHB {}\r\nHV {}\r\nМіцність ≈ {} МПа\r\n(приблизно, для сталей)",
        "{}HRC {}\r\nHB {}\r\nHV {}\r\nTensile ≈ {} MPa\r\n(approximate, for steels)",
        "{}HRC {}\r\nHB {}\r\nHV {}\r\nWytrzymałość ≈ {} MPa\r\n(w przybliżeniu, dla stali)",
    ],
    ["— (мягче 20)", "— (м'якше 20)", "— (below 20)", "— (poniżej 20)"],
    ["— (слишком твёрдо)", "— (надто твердо)", "— (too hard)", "— (zbyt twarde)"],
    // конвертер
    ["Значение", "Значення", "Value", "Wartość"],
    ["Из", "З", "From", "Z"],
    ["Длина", "Довжина", "Length", "Długość"],
    ["Масса", "Маса", "Mass", "Masa"],
    ["Давление", "Тиск", "Pressure", "Ciśnienie"],
    ["Угол", "Кут", "Angle", "Kąt"],
    ["Площадь", "Площа", "Area", "Pole"],
    ["Объём", "Об'єм", "Volume", "Objętość"],
    ["Момент", "Момент", "Torque", "Moment"],
    ["градусы °", "градуси °", "degrees °", "stopnie °"],
    ["радианы", "радіани", "radians", "radiany"],
    ["грады", "гради", "gradians", "grady"],
    ["{}°\r\n{} рад\r\n{} град\r\n{}", "{}°\r\n{} рад\r\n{} град\r\n{}", "{}°\r\n{} rad\r\n{} grad\r\n{}", "{}°\r\n{} rad\r\n{} grad\r\n{}"],
    ["мм", "мм", "mm", "mm"],
    ["см", "см", "cm", "cm"],
    ["м", "м", "m", "m"],
    ["км", "км", "km", "km"],
    ["дюйм", "дюйм", "in", "cal"],
    ["фут", "фут", "ft", "stopa"],
    ["мил", "міл", "mil", "mil"],
    ["г", "г", "g", "g"],
    ["кг", "кг", "kg", "kg"],
    ["т", "т", "t", "t"],
    ["фунт", "фунт", "lb", "funt"],
    ["унция", "унція", "oz", "uncja"],
    ["Па", "Па", "Pa", "Pa"],
    ["кПа", "кПа", "kPa", "kPa"],
    ["МПа", "МПа", "MPa", "MPa"],
    ["бар", "бар", "bar", "bar"],
    ["атм", "атм", "atm", "atm"],
    ["кгс/см²", "кгс/см²", "kgf/cm²", "kG/cm²"],
    ["мм²", "мм²", "mm²", "mm²"],
    ["см²", "см²", "cm²", "cm²"],
    ["м²", "м²", "m²", "m²"],
    ["га", "га", "ha", "ha"],
    ["дюйм²", "дюйм²", "in²", "cal²"],
    ["мл", "мл", "ml", "ml"],
    ["л", "л", "l", "l"],
    ["м³", "м³", "m³", "m³"],
    ["дюйм³", "дюйм³", "in³", "cal³"],
    ["галлон США", "галон США", "US gallon", "galon USA"],
    ["м/с", "м/с", "m/s", "m/s"],
    ["км/ч", "км/год", "km/h", "km/h"],
    ["м/мин", "м/хв", "m/min", "m/min"],
    ["миль/ч", "миль/год", "mph", "mph"],
    ["Н·м", "Н·м", "N·m", "N·m"],
    ["кгс·м", "кгс·м", "kgf·m", "kG·m"],
    ["фунт·фут", "фунт·фут", "lbf·ft", "lbf·ft"],
    // даты
    ["Между датами", "Між датами", "Between dates", "Między datami"],
    ["Дата + дни", "Дата + дні", "Date + days", "Data + dni"],
    ["Смена", "Зміна", "Shift", "Zmiana"],
    ["Сумма времени", "Сума часу", "Time sum", "Suma czasu"],
    ["С даты", "Від дати", "From date", "Od daty"],
    ["По дату", "До дати", "To date", "Do daty"],
    ["Дата", "Дата", "Date", "Data"],
    ["Прибавить дней", "Додати днів", "Add days", "Dodaj dni"],
    ["Начало", "Початок", "Start", "Początek"],
    ["Конец", "Кінець", "End", "Koniec"],
    ["Перерыв, мин", "Перерва, хв", "Break, min", "Przerwa, min"],
    ["Время 1", "Час 1", "Time 1", "Czas 1"],
    ["Время 2", "Час 2", "Time 2", "Czas 2"],
    ["Время 3", "Час 3", "Time 3", "Czas 3"],
    [
        "Дней: {}\r\nНедель: {} и дней: {}\r\nРабочих дней (пн–пт,\r\nвключая обе даты): {}",
        "Днів: {}\r\nТижнів: {} і днів: {}\r\nРобочих днів (пн–пт,\r\nвключно з обома датами): {}",
        "Days: {}\r\nWeeks: {} and days: {}\r\nWorking days (Mon–Fri,\r\nboth dates included): {}",
        "Dni: {}\r\nTygodni: {} i dni: {}\r\nDni roboczych (pn–pt,\r\nłącznie z obiema datami): {}",
    ],
    ["Отработано: {}\r\nВ часах: {}", "Відпрацьовано: {}\r\nУ годинах: {}", "Worked: {}\r\nIn hours: {}", "Przepracowano: {}\r\nW godzinach: {}"],
    ["Итого: {}\r\nВ часах: {}", "Разом: {}\r\nУ годинах: {}", "Total: {}\r\nIn hours: {}", "Razem: {}\r\nW godzinach: {}"],
    ["понедельник", "понеділок", "Monday", "poniedziałek"],
    ["вторник", "вівторок", "Tuesday", "wtorek"],
    ["среда", "середа", "Wednesday", "środa"],
    ["четверг", "четвер", "Thursday", "czwartek"],
    ["пятница", "п'ятниця", "Friday", "piątek"],
    ["суббота", "субота", "Saturday", "sobota"],
    ["воскресенье", "неділя", "Sunday", "niedziela"],
    // статистика
    ["Выборка", "Вибірка", "Sample", "Próba"],
    ["Интервал", "Інтервал", "Interval", "Przedział"],
    ["Регрессия", "Регресія", "Regression", "Regresja"],
    ["Нормальное", "Нормальний", "Normal", "Normalny"],
    ["Взвешенное", "Зважене", "Weighted", "Ważona"],
    ["Данные через ;", "Дані через ;", "Data, use ;", "Dane, rozdziel ;"],
    ["Нижний допуск", "Нижній допуск", "Lower limit", "Dolna granica"],
    ["Верхний допуск", "Верхній допуск", "Upper limit", "Górna granica"],
    ["Доверие, %", "Довіра, %", "Confidence, %", "Ufność, %"],
    ["X через ;", "X через ;", "X, use ;", "X, rozdziel ;"],
    ["Y через ;", "Y через ;", "Y, use ;", "Y, rozdziel ;"],
    ["Прогноз для X", "Прогноз для X", "Predict for X", "Prognoza dla X"],
    ["Среднее", "Середнє", "Mean", "Średnia"],
    ["Отклонение σ", "Відхилення σ", "Deviation σ", "Odchylenie σ"],
    ["От (можно пусто)", "Від (можна пусто)", "From (optional)", "Od (opcjonalnie)"],
    ["До (можно пусто)", "До (можна пусто)", "To (optional)", "Do (opcjonalnie)"],
    ["Значения через ;", "Значення через ;", "Values, use ;", "Wartości, rozdziel ;"],
    ["Веса через ;", "Ваги через ;", "Weights, use ;", "Wagi, rozdziel ;"],
    [
        "n = {}, сумма = {}\r\nСреднее: {}\r\nМедиана: {}\r\nМин {}, макс {}\r\nРазмах: {}\r\ns (выборка, n−1): {}\r\nσ (все данные, n): {}",
        "n = {}, сума = {}\r\nСереднє: {}\r\nМедіана: {}\r\nМін {}, макс {}\r\nРозмах: {}\r\ns (вибірка, n−1): {}\r\nσ (усі дані, n): {}",
        "n = {}, sum = {}\r\nMean: {}\r\nMedian: {}\r\nMin {}, max {}\r\nRange: {}\r\ns (sample, n−1): {}\r\nσ (population, n): {}",
        "n = {}, suma = {}\r\nŚrednia: {}\r\nMediana: {}\r\nMin {}, maks {}\r\nRozstęp: {}\r\ns (próba, n−1): {}\r\nσ (populacja, n): {}",
    ],
    ["Среднее: {}\r\ns = {}\r\n", "Середнє: {}\r\ns = {}\r\n", "Mean: {}\r\ns = {}\r\n", "Średnia: {}\r\ns = {}\r\n"],
    [
        "{}Разброса нет, Cpk не определён\r\nВне допуска: {} из {}",
        "{}Розкиду немає, Cpk не визначено\r\nПоза допуском: {} із {}",
        "{}No spread, Cpk is undefined\r\nOut of tolerance: {} of {}",
        "{}Brak rozrzutu, Cpk nieokreślone\r\nPoza tolerancją: {} z {}",
    ],
    [
        "{}Cp = {}, Cpk = {}\r\nВне допуска: {} из {}\r\nОжидаемый брак: {} %",
        "{}Cp = {}, Cpk = {}\r\nПоза допуском: {} із {}\r\nОчікуваний брак: {} %",
        "{}Cp = {}, Cpk = {}\r\nOut of tolerance: {} of {}\r\nExpected rejects: {} %",
        "{}Cp = {}, Cpk = {}\r\nPoza tolerancją: {} z {}\r\nOczekiwane braki: {} %",
    ],
    [
        "Среднее: {} ± {}\r\nот {}\r\nдо {}\r\nКоэф. Стьюдента: {}",
        "Середнє: {} ± {}\r\nвід {}\r\nдо {}\r\nКоеф. Стьюдента: {}",
        "Mean: {} ± {}\r\nfrom {}\r\nto {}\r\nStudent's t: {}",
        "Średnia: {} ± {}\r\nod {}\r\ndo {}\r\nWsp. Studenta: {}",
    ],
    ["Внутри: {} %\r\nМеньше: {} %\r\nБольше: {} %", "Всередині: {} %\r\nМенше: {} %\r\nБільше: {} %", "Inside: {} %\r\nBelow: {} %\r\nAbove: {} %", "Wewnątrz: {} %\r\nPoniżej: {} %\r\nPowyżej: {} %"],
    ["Среднее: {}\r\nСумма весов: {}", "Середнє: {}\r\nСума ваг: {}", "Mean: {}\r\nSum of weights: {}", "Średnia: {}\r\nSuma wag: {}"],
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    fn cyrillic(c: char) -> bool {
        ('\u{400}'..='\u{4FF}').contains(&c)
    }

    /// Все строки с кириллицей из кода программы, без комментариев и тестов.
    fn literals() -> Vec<(String, String)> {
        let mut out = Vec::new();
        for file in ["calc", "config", "forms", "hotkey", "modes", "shop", "skins", "stats", "win"] {
            let code = std::fs::read_to_string(format!("src/{}.rs", file)).unwrap().replace('\r', "");
            let code = code.split("#[cfg(test)]").next().unwrap().to_string();
            for line in code.lines().filter(|l| !l.trim_start().starts_with("//")) {
                let line = line.split(" // ").next().unwrap().replace("'\"'", "");
                for (i, part) in line.split('"').enumerate() {
                    if i % 2 == 1 && part.chars().any(cyrillic) {
                        let text = part.replace("\\r", "\r").replace("\\n", "\n");
                        out.push((file.to_string(), text.split("\\t").next().unwrap().to_string()));
                    }
                }
            }
        }
        out
    }

    #[test]
    fn everything_is_translated() {
        let known: BTreeSet<&str> = TABLE.iter().map(|r| r[0]).collect();
        assert_eq!(known.len(), TABLE.len(), "повтор в таблице");
        let all = literals();
        assert!(all.len() > 200, "{}", all.len());
        let own = ["Материалы.txt", "Матеріали.txt", "Materiały.txt", "@материалы"];
        let missing: Vec<_> = all.iter().filter(|(_, t)| !known.contains(t.as_str()) && !own.contains(&t.as_str())).collect();
        assert!(missing.is_empty(), "нет перевода: {:#?}", missing);
        let used: BTreeSet<&str> = all.iter().map(|(_, t)| t.as_str()).collect();
        let extra: Vec<_> = known.difference(&used).collect();
        assert!(extra.is_empty(), "лишнее: {:#?}", extra);
    }

    #[test]
    fn translations_are_consistent() {
        let texts = TABLE.iter().copied().chain([HELP]);
        for row in texts {
            for (lang, text) in row.iter().enumerate() {
                assert!(!text.trim().is_empty());
                assert_eq!(text.matches("{}").count(), row[0].matches("{}").count(), "{}", text);
                assert_eq!(text.matches("\r\n").count(), row[0].matches("\r\n").count(), "{}", text);
                let wrong = |c: char| match lang {
                    0 => "іїєґІЇЄҐ".contains(c),
                    1 => "ыэёъЫЭЁЪ".contains(c),
                    2 => cyrillic(c) || "ąćęłńśźżŁŚŻ".contains(c),
                    _ => cyrillic(c),
                };
                assert!(!text.chars().any(wrong), "{}: {}", LANGS[lang].0, text.lines().find(|l| l.chars().any(wrong)).unwrap());
            }
        }
    }

    /// Во всех справках одни и те же клавиши и функции.
    #[test]
    fn help_is_complete() {
        let words = |text: &str| -> BTreeSet<String> {
            text.split(|c: char| c.is_whitespace() || ",;()/".contains(c))
                .filter(|w| {
                    w.starts_with("Ctrl+") || w.starts_with("Alt+") || w.starts_with("Arc") || w.contains("To") && *w != "Tolerancje:" || ["Sin", "Gcd", "IRR", "DDB", "Std", "Median", "F1", "F4", "F10"].contains(w)
                })
                .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric() && c != '+').split('…').next().unwrap().to_string())
                .collect()
        };
        let ru = words(HELP[0]);
        assert!(ru.len() > 60, "{}", ru.len());
        for (i, text) in HELP.iter().enumerate() {
            let other = words(text);
            assert_eq!(ru.symmetric_difference(&other).collect::<Vec<_>>(), Vec::<&String>::new(), "{}", LANGS[i].0);
            assert_eq!(text.lines().count(), HELP[0].lines().count(), "{}", LANGS[i].0);
        }
    }

    #[test]
    fn languages() {
        assert_eq!(["ru", "uk", "en", "pl"].map(index), [Some(0), Some(1), Some(2), Some(3)]);
        assert_eq!([0x0419, 0x0422, 0x0415, 0x0409, 0x0407].map(from_windows), [0, 1, 3, 2, 2]);
        assert_eq!(fill("{} из {}!", &[&1, &"b"]), "1 из b!");
    }
}
