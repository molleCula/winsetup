# Настройка Windows

Установщик программ после переустановки Windows. Rust + Tauri.

Как пользоваться и что лежит где, написано в [app/README.txt](app/README.txt).

Сборка (нужны Rust и Visual Studio Build Tools):

```powershell
cd app\src-tauri
cargo build --release
```

Готовый файл: `app\src-tauri\target\release\winsetup.exe`.
