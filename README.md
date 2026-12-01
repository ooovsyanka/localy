# localy

Минималистичный лаунчер и менеджер локальных серверов Minecraft для Windows, написанный на Rust (`eframe` / `egui`).

## Скриншоты

<table>
  <tr>
    <td><img src="docs/screenshots/console.jpg" alt="Консоль сервера" /></td>
    <td><img src="docs/screenshots/create-server.png" alt="Создание сервера" /></td>
  </tr>
  <tr>
    <td><img src="docs/screenshots/server-settings.jpg" alt="Настройки и server.properties" /></td>
    <td><img src="docs/screenshots/core-installer.jpg" alt="Библиотека и установка ядер" /></td>
  </tr>
</table>

## Возможности

- Управление несколькими локальными серверами из одного окна (старт, рестарт, остановка, принудительное завершение).
- Встроенная консоль с поддержкой ANSI/Minecraft-цветов, историей команд, выделением текста и отображением TPS / MSPT / онлайна.
- Создание новых серверов и импорт существующих папок с редактированием `server.properties`, аргументов JVM, пресетов и выделения ОЗУ.
- Библиотека ядер с загрузкой актуальных сборок: Vanilla, Paper, Purpur, Folia, Leaf, CanvasMC, Pufferfish, Patina, DivineMC, PumpkinMC, Minestom, Fabric, Quilt, Forge, NeoForge, Mohist, Arclight.
- Автоматическое принятие EULA и обработка внутриигрового `/restart`.
- Портативный режим: достаточно положить `localy.json` рядом с `localy.exe`.

## Структура проекта

```text
src/
├── main.rs          # точка входа, шрифты, окно
├── config.rs        # конфиги, детектор ядер и RAM
├── cores/           # каталог ядер, API-клиенты, загрузчик
├── server/          # управление процессами, парсер логов, ANSI, SLP
└── ui/              # интерфейс, виджеты, консоль и модальные окна
```

## Сборка (Windows)

Требуется Rust toolchain (`x86_64-pc-windows-gnullvm` или `x86_64-pc-windows-gnu` с `windres` в `PATH`):

```bash
cargo build --release
```

Готовый автономный бинарник собирается в `target/release/localy.exe`.
