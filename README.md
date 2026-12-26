<div align="center">

<img src="docs/banner.jpg" alt="WinSetup: две аниме-девочки и логотип" width="100%">

**[Русский](#-русский) · [English](#-english)**

[![Сборка](../../actions/workflows/build.yml/badge.svg)](../../actions/workflows/build.yml)
&nbsp;**[⬇ Скачать / Download](../../releases/latest)**

</div>

---

## 🌸 Русский

Переустановил Windows? Отметь нужное, нажми **«Установить»** и иди пить чай. (ﾉ◕ヮ◕)ﾉ*:･ﾟ✧

<img src="docs/programs.png" alt="Раздел «Программы»" width="100%">

### ✨ Что умеет

- 📦 Ставит программы через **WinGet**, из **Microsoft Store** и из последних релизов **GitHub**.
- 🧩 Все Microsoft Visual C++ и DirectX для старых игр одной галочкой.
- 🎮 Лаунчеры, браузеры, VPN-клиенты, приложения с ИИ.
- 🧹 Удаляет лишние встроенные приложения Windows.
- ☁️ Удаляет OneDrive и переносит файлы обратно на рабочий стол, в Документы и Изображения.
- 📋 **Команды**: копируются одним щелчком, приложение само их не запускает.
- ➕ Свои разделы и программы добавляются прямо в окне.
- 🎨 135 тем, светлая и тёмная. По умолчанию ASUS ROG Ally.
- 🤖 **Экспорт** кладёт в файл инструкцию для нейросети: отдай ей файл, напиши, что изменить, и загрузи ответ кнопкой **«Импорт»**.

### 🚀 Как пользоваться

1. Скачай `winsetup.exe` из [Releases](../../releases/latest) и положи на флешку.
2. Запусти его на свежей Windows.
3. Отметь программы и нажми **«Установить»**.

| Откуда | Когда |
| --- | --- |
| WinGet | основной источник |
| Официальный сайт | если программы нет в WinGet; кнопка «Перейти на сайт» есть на карточках |
| Microsoft Store | только если больше нигде нет |

Рядом с `.exe` появятся `programs.json` (твой список), `settings.json` (тема) и `winsetup.log` (журнал).
**«Вернуть стандартные»** возвращает встроенный список, а прежний сохраняет в `programs.backup.json`.

> [!NOTE]
> Нужны WinGet и WebView2, в Windows 11 они обычно уже есть. Файл не подписан сертификатом, поэтому SmartScreen может предупредить о неизвестном издателе.

---

### 🐧 Linux

<img src="docs/linux.png" alt="Версия для Linux" width="100%">

Возьми из [Releases](../../releases/latest) файл `AppImage` (подходит почти любому дистрибутиву), `.deb` или `.rpm`.

```bash
chmod +x WinSetup_*.AppImage
./WinSetup_*.AppImage
```

- Программы ставятся через **Flatpak** с Flathub. Если его нет, команда установки есть в разделе **«Команды»**.
- VPN-клиенты берутся из релизов GitHub: `.deb`, `.rpm` или AppImage.
- У AppImage список лежит рядом с файлом, у `.deb` и `.rpm` в `~/.config/winsetup`.

---

## 🎀 English

Fresh Windows install? Tick what you need, press **Install** and go grab some tea. (｡•̀ᴗ-)✧

The interface is in Russian.

<img src="docs/themes.png" alt="Theme picker" width="100%">

### ✨ Features

- 📦 Installs apps through **WinGet**, the **Microsoft Store** and the latest **GitHub** releases.
- 🧩 Every Microsoft Visual C++ package, plus DirectX for older games, with one tick.
- 🎮 Game launchers, browsers, VPN clients and AI apps.
- 🧹 Removes built-in Windows apps you don't want.
- ☁️ Removes OneDrive and moves your files back to Desktop, Documents and Pictures.
- 📋 **Commands**: copy with one click. The app never runs them itself.
- ➕ Add your own sections and apps from the window.
- 🎨 135 themes, light and dark. ASUS ROG Ally by default.
- 🤖 **Export** includes instructions for an AI assistant: hand it the file, say what to change, then load the answer with **Import**.

<img src="docs/commands.png" alt="Commands section" width="100%">

### 🚀 How to use

1. Download `winsetup.exe` from [Releases](../../releases/latest) and put it on a USB stick.
2. Run it on the fresh Windows.
3. Tick the apps and press **«Установить»** (Install).

WinGet and WebView2 are required; Windows 11 usually has both. The file is not code-signed, so SmartScreen may warn about an unknown publisher.

---

### 🐧 Linux

Grab the `AppImage`, `.deb` or `.rpm` from [Releases](../../releases/latest). Apps are installed with **Flatpak** from Flathub, VPN clients from GitHub releases. You can add your own apps, sections and commands just like on Windows.

---

## 🛠 Сборка / Build

GitHub сам тестирует и собирает `.exe` после каждого изменения в `app/`.
GitHub tests and builds the `.exe` after every change in `app/`.

Локально / locally (Rust + Visual Studio Build Tools):

```powershell
cd app\src-tauri
cargo test --release
cargo build --release
```

```
app/ui/                             интерфейс / UI
app/src-tauri/src/main.rs           логика / backend
app/src-tauri/programs.default.json стандартный список / default list
```

## 💜 Благодарности / Credits

- Темы / themes: [Zevarix Themes](https://github.com/zevarix/themes) (MIT).
- Значки / icons: [thesvg.org](https://thesvg.org). Логотипы принадлежат их владельцам / logos belong to their owners.
- Девочки на баннере созданы в Gemini / the girls on the banner were generated with Gemini.
