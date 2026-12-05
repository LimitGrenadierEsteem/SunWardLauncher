//! Launcher localization resources. Stable runtime keys are never translated.
use serde::{Deserialize, Serialize};
pub mod catalog;
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language { Ru, Fr, Es, #[default] #[serde(other)] En }
impl Language {
    pub const ALL: [Self; 4] = [Self::En, Self::Ru, Self::Fr, Self::Es];
    pub fn native_name(self) -> &'static str { match self { Self::En => "English", Self::Ru => "Русский", Self::Fr => "Français", Self::Es => "Español" } }
    pub fn tr(self, en: &'static str, ru: &'static str) -> &'static str {
        match self { Self::Ru => catalog::lookup(self, en).unwrap_or(ru), _ => catalog::lookup(self, en).unwrap_or(en) }
    }
    pub fn feature<'a>(self,title:&'a str,help:&'a str)->(&'a str,&'a str) {
        if self!=Self::Ru {return (catalog::for_language(self,title),catalog::for_language(self,help));}
        match title {
            "Performance overlay"=>("Мониторинг FPS","Показывает FPS, время кадра и использование памяти. F1 переключает панель."),
            "Ray tracing"=>("Трассировка лучей","Включает поддерживаемое непрямое освещение. Может существенно увеличить нагрузку на GPU."),
            "Full textures"=>("Полные текстуры","Запрашивает текстуры высокого разрешения; увеличивает расход VRAM и RAM."),
            "HDR"=>("HDR","Вывод HDR10/scRGB при поддержке дисплея, Windows и runtime."),
            "PlayStation pads"=>("Геймпады PlayStation","Поддержка DualSense и DualShock 4 через USB или Bluetooth."),
            "Input profile"=>("Профиль управления","ПК: клавиатура и мышь. Доступны Xbox, PlayStation и автоматический выбор."),
            "Rumble"=>("Вибрация","Включает вибрацию геймпада и регулирует её интенсивность."),
            "Mouse look"=>("Управление камерой мышью","ПК: F2 переключает указатель меню и камеру. Esc освобождает указатель. Здесь настраивается чувствительность."),
            "Keep the PC responsive"=>("Отзывчивость системы","Снижает приоритет игры, оставляя больше времени другим приложениям."),
            "Leave 2 cores for the desktop"=>("Два ядра для системы","На ПК с 6 и более логическими ядрами резервирует два для других приложений."),
            "Keyboard hints"=>("Подсказки клавиатуры","Управляет отображением подсказок клавиатуры и мыши."),
            "Frame cap"=>("Ограничение FPS","Устанавливает фиксированную частоту кадров; не увеличивает базовый FPS."),
            "Upscaler"=>("Масштабирование","Выбирает штатный масштабатор игры, простое растяжение или AMD FSR."),
            "FSR quality"=>("Качество FSR","Выбирает внутренний масштаб рендера для FSR. Качество влияет на нагрузку GPU."),
            "FSR sharpness"=>("Резкость FSR","Настраивает резкость после масштабирования в диапазоне 0–1."),
            "Frame generation"=>("Генерация кадров","Интерполирует кадры при поддержке FSR 3. Не ускоряет игровую симуляцию."),
            "Performance readout"=>("Статистика производительности","Записывает показатели кадра и ресурсов. Диагностика создаёт накладные расходы."),
            _=>(title,help),
        }
    }
    pub fn preset_name(self,preset:&str)->&'static str {
        self.tr(crate::presets::label(preset),match preset {
            crate::presets::EXPERIMENTAL=>"Экспериментальный",
            crate::presets::LOOK=>"Визуальные улучшения",
            crate::presets::CUSTOM=>"Пользовательский",
            _=>"Стабильный",
        })
    }
    pub fn preset_help(self,preset:&str)->&'static str {
        self.tr(crate::presets::blurb(preset),match preset {
            crate::presets::EXPERIMENTAL=>"Стабильный режим плюс экспериментальные оптимизации загрузки, предварительного чтения и списков команд. Прирост не гарантирован. Отдельный кэш.",
            crate::presets::LOOK=>"Стабильный режим с визуальными исправлениями и улучшенной трансляцией шейдеров для совместимых локальных сборок.",
            crate::presets::CUSTOM=>"Стабильный режим с пользовательскими настройками World, включая профиль консоли и освещение.",
            _=>"Полноценное изображение, многопоточная отправка команд, буферы на GPU и штатные настройки памяти.",
        })
    }
    pub fn tab(self,i:usize,en:&'static str)->&'static str {
        self.tr(en,["Игра","Экран","Опции","О программе","Runtime","Функции"].get(i).copied().unwrap_or(en))
    }
    pub fn group(self, key: &str) -> &str {
        match key {
            "Submission / copy-back" => self.tr("Submission / copy-back","Отправка команд / copy-back"),
            "Textures / streaming" => self.tr("Textures / streaming","Текстуры / стриминг"),
            "Memory / lifetime" => self.tr("Memory / lifetime","Память / жизненный цикл"),
            "CPU / descriptors" => self.tr("CPU / descriptors","CPU / дескрипторы"),
            "Diagnostics" => self.tr("Diagnostics","Диагностика"),
            _ => key,
        }
    }
    pub fn option(self, key: &str, english_title: &'static str) -> (&'static str,&'static str) {
        let id=format!("advanced.{}",key.strip_prefix("SCARLETT_").unwrap_or(key));
        (catalog::lookup(self,&format!("{id}.title")).unwrap_or(english_title),
         catalog::lookup(self,&format!("{id}.description")).unwrap_or(self.tr("No description available.","Описание отсутствует.")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn every_advanced_option_has_all_languages() {
        for s in crate::advanced_launch::OPTIONS {
            let id=format!("advanced.{}",s.key.strip_prefix("SCARLETT_").unwrap());
            for lang in Language::ALL {
                assert!(catalog::lookup(lang,&format!("{id}.title")).is_some(),"{lang:?}: missing title {}",s.key);
                assert!(catalog::lookup(lang,&format!("{id}.description")).is_some(),"{lang:?}: missing description {}",s.key);
                let (title,help)=lang.option(s.key,s.title);
                assert!(!title.trim().is_empty() && help.trim().len()>20, "{lang:?}: incomplete translation {}", s.key);
            }
        }
    }
    #[test] fn stable_language_codes() {
        assert_eq!(serde_json::to_string(&Language::Ru).unwrap(),"\"ru\"");
        assert_eq!(Language::default(),Language::En);
    }
}
