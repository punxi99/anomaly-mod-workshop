# Anomaly Workshop · 2.0 Beta 1

Менеджер модов на Rust для Windows x64 и macOS 14+ на Apple Silicon.

[Скачать релиз](https://github.com/punxi99/anomaly-mod-workshop/releases/tag/v2.0.0-beta.1) · [Инструкция для Windows](WINDOWS.md) · [Инструкция для macOS](MACOS.md)

| Платформа | Файл | Назначение |
|---|---|---|
| Windows x64 | Anomaly-Workshop-Windows-x64.exe | Синхронизация с хостом RayLink b73, каталог и ZIP |
| macOS arm64 | Anomaly-Workshop-macOS-arm64.zip | Отдельный профиль и запуск нативной Anomaly 1.5.3 |
| Обе платформы | Anomaly-Workshop-Source-v2.0.0-beta.1.zip | Исходники Rust, ресурсы, тесты и сборка приложения |

В поставку не входят игра и движок. Нативный режим Mac предназначен для одиночной игры. Для сетевой игры по-прежнему требуется совместимый движок RayLink. Версия Mac собрана на Windows и пока не запускалась на реальном Mac. У приложения локальная подпись ad hoc без нотариализации Apple.

## Сборка

Установите стабильный Rust с поддержкой edition 2024 и инструменты сборки для вашей ОС. Из корня проекта выполните следующие команды.

```sh
cargo test --locked --release
cargo build --locked --release
```

В [MACOS.md](MACOS.md) описана упаковка приложения с помощью bundle.py. Параметры CLI и тестовой установки для Windows приведены в [WINDOWS.md](WINDOWS.md).

Ветка main содержит стабильную мастерскую 1.2.0 и канал пакетов b73. Код отдельного выпуска 2.0 Beta 1 находится в теге v2.0.0-beta.1.
