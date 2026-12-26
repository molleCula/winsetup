Приложение для установки программ после переустановки Windows (Rust + Tauri).

Сборка (нужны Rust и Microsoft C++ Build Tools с Windows SDK):
  cd src-tauri
  cargo test
  cargo build --release
Готовый файл: src-tauri\target\release\winsetup.exe (копия в dist\winsetup.exe)

На флешку копируется winsetup.exe. Рядом с ним появятся programs.json
(ваши разделы и программы), settings.json (тема) и winsetup.log.
Темы в «Оформлении» взяты из Zevarix Themes (MIT), файл ui/themes.js.
«Экспорт» сохраняет текущий список в один файл вместе с объяснением
для нейросети (src-tauri/ai-instructions.json), «Импорт» загружает его.
«Вернуть стандартные» возвращает встроенный список (programs.default.json).
Перед сбросом и импортом прежние файлы копируются в *.backup.json.
На новой Windows нужны WinGet и WebView2, в Windows 11 они обычно уже есть.
