<div align="center">

<h1>TheButcherLauncher</h1>

<h3>Зимний игровой лаунчер для <strong>MiStrike</strong> от The Butcher Studios</h3>

<a href="https://github.com/theogyrdima/TheButcherLauncher"><img src="./assets/badges/repository.svg" alt="TheButcherLauncher на GitHub"></a>
<a href="https://github.com/theogyrdima/TheButcherLauncher/releases/latest"><img src="./assets/badges/status.svg" alt="Статус: активен"></a>
<a href="https://github.com/theogyrdima/TheButcherLauncher/stargazers"><img src="./assets/badges/stars.svg" alt="Звёзды на GitHub"></a>

<p><strong>Текущая версия: 1.11.7</strong></p>

</div>

---

## О лаунчере

**TheButcherLauncher** — единая точка входа в игры The Butcher Studios. Лаунчер запускает и обновляет **MiStrike**, синхронизирует прогресс и настройки через **TheButcherID**, встраивает настоящие разделы MiBucks и чатов с сайта, помогает собрать команду для совместной игры и остаётся в системном трее.

- **MiStrike**: запуск, установка в выбранную папку, автопроверка обновлений и кнопка «Обновить», резервные копии и восстановление файлов игры.
- **TheButcherID**: вход через OAuth 2.0 + PKCE, автоматическая синхронизация прогресса и переносимых настроек, Discord Rich Presence.
- **Карточка профиля**: настоящая HTML-карточка с сайта TheButcherID в WebView2 — со всеми стилями и эффектами (Classic, Gold, Noir, Diamond, Galaxy и другие), 3D-наклоном, бликами и частицами. Кнопки «Редактировать профиль» и «Выйти» с подтверждением внутри карточки.
- **MiBucks**: встроенная страница TheButcherID (`/app/wallet`) с реальным балансом, управлением, аналитикой и историей операций.
- **Чаты**: раздел «Чаты» в сайдбаре — это настоящая страница чатов TheButcherID (`/app/chats`) в прозрачном WebView2. Глобальный поиск пользователей, заявки в друзья, личные сообщения, непрочитанные и галочки прочтения приходят прямо с сайта; фон полностью прозрачный, в стиле лаунчера.
- **Команда и «Играть вместе»**: компактная стеклянная панель «Команда» на «Главной». Когда вы один — окно маленькое; при появлении участников оно показывает участников, хоста и статус команды. Панель с тем же матовым фоном и цветом, что у бокового меню, без рамки и тени; аватары только из TheButcherID, а при отсутствии фото — сайтовые градиент и инициалы; у кнопок нет светлой обводки; кнопка **«Играть вместе»** находится только на «Главной» и открывает минималистичное меню в стиле игровых опций: приглашения, друзья, подключение к комнате и выход из команды. При запуске MiStrike все участники команды автоматически попадают в одно лобби; уже запущенная игра получает команду подключения.
- **Уведомления**: собственные всплывающие уведомления на рабочем столе о приглашениях сыграть и завершении загрузки игры, звуки уведомлений о новых заявках в друзья и приглашениях.
- **Автозапуск и трей**: скрытый старт в трее, иконка в системном трее, меню «Открыть / Выход».
- **Оформление**: матовое стекло и акрил, зимний снег (1 ноября — 31 января) и гирлянда, тёмная чёрно-белая тема разделов, чистый интерфейс без технических подробностей, иконки навигации из TheButcherID (Lucide), плавные пружинные анимации панелей и кнопок, надёжное перетаскивание окна даже поверх встроенных страниц, переназначаемые горячие клавиши.
- **Установщик Windows**: Inno Setup, установка в `C:\Program Files\TheButcherLauncher`, ярлыки в меню «Пуск» и на рабочем столе, деинсталлятор.

---

## Установка

### Вариант 1 — установщик (рекомендуется)

1. Откройте [**Releases**](https://github.com/theogyrdima/TheButcherLauncher/releases/latest).
2. Скачайте `TheButcherLauncher-Setup-1.11.7.exe`.
3. Запустите установщик и следуйте шагам мастера.
4. Запустите **TheButcherLauncher** с рабочего стола или из меню «Пуск».

Установщик ставит лаунчер в `C:\Program Files\TheButcherLauncher`, создаёт ярлыки и не удаляет существующие `account.json`, `settings.json` и данные игры.

### Вариант 2 — портативный запуск

Скачайте `TheButcherLauncher.exe` из [Releases](https://github.com/theogyrdima/TheButcherLauncher/releases/latest) и запустите без установки.

---

## Системные требования

| Требование | Значение |
|---|---|
| ОС | Windows 10 / 11 (x64) |
| Память | 4 ГБ и выше |
| WebView2 | Microsoft Edge WebView2 Runtime (входит в Windows 10/11; нужен для карточки профиля, MiBucks и чатов) |
| Сеть | Интернет для входа в TheButcherID, чатов, MiBucks и обновлений |
| Место на диске | Место под лаунчер и игру MiStrike |

---

## Скриншоты

| Главная | Команда на «Главной» | Аккаунт |
| --- | --- | --- |
| ![Главная](docs/screenshots/home.png) | ![Команда](docs/screenshots/team.png) | ![Аккаунт](docs/screenshots/account.png) |

| Чаты (встроенный TheButcherID) | MiBucks (встроенный TheButcherID) | Настройки |
| --- | --- | --- |
| ![Чаты](docs/screenshots/friends.png) | ![MiBucks](docs/screenshots/mibucks.png) | ![Настройки](docs/screenshots/settings.png) |

| Помощь | Игра запущена |
| --- | --- |
| ![Помощь](docs/screenshots/help.png) | ![Игра запущена](docs/screenshots/running.png) |

---

## Сборка из исходников

Нужны Rust (MSVC), Windows SDK и Inno Setup 6 для установщика.

```powershell
cargo build --release
cargo run --release --example patch_resources -- target\release\TheButcherLauncher.exe assets\icon_256.png
Copy-Item target\release\TheButcherLauncher.exe .\TheButcherLauncher.exe -Force

# Установщик (Inno Setup 6)
& "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" installer\TheButcherLauncher.iss
```

Подробная документация по архитектуре, интеграции с TheButcherID, флагам разработки и скриншотам — в [`docs/DEVELOPMENT.md`](docs/DEVELOPMENT.md).

---

## Ссылки

- [Репозиторий TheButcherLauncher](https://github.com/theogyrdima/TheButcherLauncher)
- [Releases и установщик](https://github.com/theogyrdima/TheButcherLauncher/releases)
- [Сообщить о проблеме](https://github.com/theogyrdima/TheButcherLauncher/issues)
- [TheButcherID](https://thebutcherid.thebutcherid.workers.dev)
- [MiStrike](https://github.com/theogyrdima/mistrike)

---

<div align="center">

**The Butcher Studios · 2026**

</div>
