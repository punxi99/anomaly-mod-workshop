# Anomaly Workshop для macOS · Apple Silicon

Бета-версия для macOS 14+ и процессоров Apple Silicon. Приложение собрано для arm64. В архиве только менеджер. Требуются чистые данные Anomaly 1.5.3 и отдельно установленный движок для macOS.

## Первый запуск

1. Установите [stalker-anomaly-silicon-apple v0.1.3](https://github.com/Premium00/stalker-anomaly-silicon-apple/releases/tag/v0.1.3) в «Программы». Откройте лаунчер и установите Anomaly 1.5.3. Модпак необязателен. Можно использовать архив Anomaly-1.5.3-Full.2.7z. Проверьте запуск самой игры, затем закройте её.
2. Распакуйте Anomaly-Workshop-macOS-arm64.zip и перенесите Anomaly Workshop.app в «Программы». Приложение имеет локальную подпись ad hoc без Apple Developer ID и нотариализации. Политика безопасности вашего Mac может ограничить запуск.
3. Откройте мастерскую. По умолчанию она ищет ~/Library/Application Support/stalker-anomaly-silicon-apple/Anomaly. Для другой установки выберите каталог Anomaly с вложенной папкой db.
4. Нажмите «Проверить игру». Проверяются расположение и размеры 67 обязательных архивов. Первый запуск выполните без модов.
5. В каталоге выберите один мод, сохраните профиль и нажмите «Играть с профилем». Для возврата к предыдущему набору используйте «Откатить изменения». Снятые галочки отключают моды после сохранения профиля, файлы остаются на диске. Код RLM1 меняет выбор, а не активный профиль.

## Профили

Папка ~/Library/Application Support/Anomaly Workshop содержит настройки, downloads и Profiles. Для каждой установки создаётся отдельный профиль по полному пути. Внутри профиля находятся Mods/modlist.json, папки отдельных модов и launch.log. Игровые настройки и сохранения появляются в профиле только в изолированном режиме. Кнопки запуска используют движок из stalker-anomaly-silicon-apple.app или anomaly.app в /Applications и ~/Applications. Для собственного исполняемого файла доступна переменная SILICONAPPLE_ENGINE. Основной лаунчер использует свои настройки и сохранения.

### Совместный режим с RayLink

Если игра запускается из сборки RayLink, задайте переменные окружения приложения в LSEnvironment файла Info.plist: RAYLINK_DATA — каталог данных Anomaly, RAYLINK_ENGINE — путь к исполняемому файлу anomaly. Для этой папки мастерская использует стандартные appdata, сохранения и лаунчер RayLink: сохранения лежат в ~/Library/Application Support/Anomaly/appdata/savedgames, моды остаются в профиле мастерской. Для любой другой папки игры продолжает действовать изолированный профиль. Переменная SILICONAPPLE_ENGINE относится только к изолированному режиму.

Ссылки на форматы [модов](https://github.com/Premium00/stalker-anomaly-silicon-apple/blob/v0.1.3/engine/docs/ios-port/MOD-MANAGER.md) и [архивов игры](https://github.com/Premium00/stalker-anomaly-silicon-apple/blob/v0.1.3/launcher/Sources/SiliconApple/Resources/anomaly-153-files.json).

## Ограничения

Каталог унаследован от Windows b73. Игровая совместимость семи модов с нативным движком и Metal не проверена. Начните без Screen Space Shaders. Если игра завершилась при запуске, посмотрите launch.log в профиле. Установка в папку с bin/AnomalyCoopDX11AVX.exe переключает мастерскую в режим обслуживания Windows-сборки RayLink b73. Только там доступны синхронизация хоста и ZIP. Не запускайте синхронизацию во время игры на другом компьютере. Поддержка macOS в менеджере не портирует сетевой движок.

## Сборка на Mac

Нужны Rust stable с поддержкой edition 2024, Python 3 и Xcode Command Line Tools. Выполните в каталоге проекта на Apple Silicon.

```sh
export MACOSX_DEPLOYMENT_TARGET=14.0
cargo test --locked --release
cargo build --locked --release --target aarch64-apple-darwin
python3 bundle.py target/aarch64-apple-darwin/release/anomaly-workshop
```

Для воспроизводимой упаковки задайте перед bundle.py переменные окружения: RAYLINK_DATA, RAYLINK_ENGINE и SILICONAPPLE_ROOT попадут в LSEnvironment, а WORKSHOP_ARCHIVES=<каталог с архивами модов> вложит их в Contents/Resources/Archives до подписи. Архив и .app появятся в dist. Скрипт применяет локальную подпись и вызывает codesign --verify --strict на Mac. Готовый архив из этой поставки собран кросс-компиляцией на Windows и проверен без запуска на Mac. Для теста профиля с настоящими архивами задайте TEST_ANOMALY и TEST_CACHE и запустите cargo test --release native_profile_roundtrip -- --ignored. Для Windows см. WINDOWS.md.

