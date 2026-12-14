//! Два языка интерфейса. Строки пишутся прямо в месте использования: `tr("Файлы", "Files")`.

use std::sync::atomic::{AtomicU8, Ordering};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Lang {
    #[default]
    Ru,
    En,
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

pub fn set_lang(lang: Lang) {
    CURRENT.store(lang as u8, Ordering::Relaxed);
}

pub fn lang() -> Lang {
    if CURRENT.load(Ordering::Relaxed) == 1 { Lang::En } else { Lang::Ru }
}

pub fn tr(ru: &'static str, en: &'static str) -> &'static str {
    match lang() {
        Lang::Ru => ru,
        Lang::En => en,
    }
}

/// Склонение для русского: 1 файл, 2 файла, 5 файлов.
pub fn count(n: usize, ru: [&str; 3], en: [&str; 2]) -> String {
    match lang() {
        Lang::En => format!("{n} {}", if n == 1 { en[0] } else { en[1] }),
        Lang::Ru => {
            let (m10, m100) = (n % 10, n % 100);
            let w = if m10 == 1 && m100 != 11 {
                ru[0]
            } else if (2..=4).contains(&m10) && !(12..=14).contains(&m100) {
                ru[1]
            } else {
                ru[2]
            };
            format!("{n} {w}")
        }
    }
}

pub fn status_label(s: ss14midi_core::Status) -> &'static str {
    match s {
        ss14midi_core::Status::Ok => tr("Пройдёт", "Fits"),
        ss14midi_core::Status::Warn => tr("На грани", "Borderline"),
        ss14midi_core::Status::Over => tr("Не пройдёт", "Too dense"),
    }
}
