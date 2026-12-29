# MySmooth v1.3

Неофициальная модификация Smooth 0.6.0 от 28.12.2026.
Исходный проект [fursonek/smooth](https://github.com/fursonek/smooth).
Авторские права на исходный код принадлежат участникам Smooth.
Лицензия проекта GPL-3.0-only. Файлы лицензий отдельных модулей сохранены.

Версия 1.3 сохраняет совместимость с профилями 1.0, 1.1 и 1.2. Настройка bar.main_button управляет постоянной центральной кнопкой. По умолчанию кнопка видна. При отключении сохраняются её позиция в настройках, доступ к меню и временные индикаторы.

Коснись краем перетаскиваемого значка другого приложения или папки. При появлении плюса отпусти кнопку мыши для объединения. Для перестановки доведи значок до центра соседнего и отпусти. Программа сохраняет изменения только при отпускании. Анимации значков и раскрытия папок учитывают настройки движения. Проверка обновлений исходного Smooth отключена.

## Сборка в Windows 11 x64

Нужны Rust stable для Windows x64 MSVC и Visual Studio Build Tools с компонентами C++ и Windows SDK. Команды выполняются в каталоге Source.

    cargo test --locked --workspace
    cargo build --locked --release -p smooth-shell
    .\target\release\MySmooth.exe --version
    .\target\release\MySmooth.exe --try

## Проверка интерфейса в Windows

Встроенная команда рисует меню с демонстрационными данными в PNG.

    .\target\release\MySmooth.exe --render start-all apps.png ru
    .\target\release\MySmooth.exe --render start-folders covers.png ru
    .\target\release\MySmooth.exe --render start-folder-open folder.png ru
    .\target\release\MySmooth.exe --render start-folder-open light.png light ru scale=1.5
    .\target\release\MySmooth.exe --render start-folder-drag drop.png ru

## Параметры поставляемой сборки

Использованы Rust 1.101.0, MinGW-w64 GCC 14 POSIX и GNU windres. Сборка из Linux с целевой платформой x86_64-pc-windows-gnu.

    cargo build --locked --release --target x86_64-pc-windows-gnu -p smooth-shell
    cargo check --locked --workspace --all-targets --target x86_64-pc-windows-gnu
    cargo test --locked -p smooth-core -p smooth-motion -p smooth-shapes

Тесты ядра, анимационных функций и геометрии проходили на x86_64-unknown-linux-gnu. Тесты Windows были проверены компилятором. Для проверки на Windows используй команды выше.
