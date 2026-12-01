# localy

Минималистичный лаунчер и менеджер локальных серверов Minecraft для Windows, написанный на Rust (`eframe` / `egui`).

![Консоль localy](docs/screenshots/console.jpg)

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

## Code Signing Policy

Free code signing provided by [SignPath.io](https://signpath.io/), certificate by [SignPath Foundation](https://signpath.org/).

- **Committers, reviewers, and approvers**: [@ooovsyanka](https://github.com/ooovsyanka)
- **Privacy**: `localy` does not collect, store, or transmit any personal user data or telemetry. Network requests are made solely to fetch Minecraft server core builds and check for application updates on GitHub Releases.
- **License**: [GNU General Public License v3.0](LICENSE)

