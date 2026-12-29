# TheButcherLauncher

Зимний игровой лаунчер для **MiStrike.exe** в стиле матового стекла. На «Главной» присланная пастельная иллюстрация комнаты занимает **всё окно** без рамки: сайдбар — матовая стеклянная панель с сильным гауссовым размытием картинки позади (24 px) и тёмной тонировкой, текст и кнопки поверх неё чёткие. На «Настройках», «Помощи» и «Аккаунте» фон — **матовое стекло поверх системы**: Windows Acrylic (`SetWindowCompositionAttribute` / `ACCENT_ENABLE_ACRYLICBLURBEHIND` на Windows 10 и 11) размывает всё, что находится за окном, в мягкие цветовые пятна; тёмная тонировка без белой дымки. Окно обрезано по скруглённому контуру (радиус 22 px), поэтому акрил не вылезает серыми уголками. Кнопки действий белые с тёмным текстом; кнопки окна — простые иконки без фона; обводок и рамок нет. На «Главной» (выбрана игра MiStrike) акцент — **#BD1252**: тёмно-сливовое матовое стекло сайдбара, активный пункт меню, плашка статуса и кнопка «Запустить». В разделах «Настройки», «Помощь» и «Аккаунт» тема строго чёрно-белая: почти чёрное стекло сайдбара с белым активным пунктом, белые акценты и кнопки. Версия — **0.1.0**.

Готовый файл: **`TheButcherLauncher.exe`** в корне проекта.

![Главная](docs/screenshots/home.png)

## Что есть

- **Запуск MiStrike.exe** из `D:\MiStrikeBuild\MiStrikeRelease\MiStrike.exe` (путь меняется в настройках).
- **MiStrike на весь экран**: пастельная комната из присланного арта заливает всё окно; затемнение плавно уходит из-под меню разделов вглубь арта. Статус, размер и дата файла, кнопка «Запустить» цвета акцента **#BD1252** с белым текстом и белая кнопка «…» расположены слева поверх мягкой сливовой вуали. При движении курсора фон комнаты работает как объёмная 3D-карточка: плавно наклоняется в перспективе (yaw/pitch), смещается в противофазе курсору и слегка подсвечивается в его сторону.
- **Меню действий «…»**: компактное контекстное меню на матовом стекле (фон — то же размытие 24 px, что у сайдбара, с тёмной тонировкой) и плавной анимацией появления: «Настройки игры», «Удалить игру» (с подтверждением), «Добавить ярлык на рабочий стол» (MiStrike.lnk), «Проверить наличие обновлений», «Восстановить» (возвращает удалённые или изменённые файлы игры из резервной копии в `%APPDATA%\TheButcherLauncher\game_backup`). Пункты выбираются и активируются мышью; Esc закрывает меню.
- **Три сценария после запуска**: свернуть лаунчер и вернуть после выхода из игры, закрыть лаунчер или оставить открытым с таймером.
- **Живой сайдбар**: обновлённая иконка-снежинка на сливовом стекле, версия `v0.1.0`, навигация (Главная / Настройки / Помощь / Аккаунт).
- **Аккаунт**: раздел в сайдбаре (горячая клавиша `4`) со входом через **TheButcherID** (OAuth 2.0 + PKCE, loopback-callback `http://127.0.0.1:47821/oauth/thebutcherid/callback`). Кнопка «Войти через TheButcherID» открывает браузер: на сайте TheButcherID пользователь входит через Google или Telegram и разрешает доступ. После входа показывается **настоящая карточка профиля с сайта TheButcherID** (`id-hero`): HTML/CSS/JS карточки (`assets/profile_card.html`) рендерит прозрачный дочерний WebView2 (crate `wry`), а лаунчер подставляет в неё имя, `@username`, e-mail, фото (`avatar_url` из Telegram) или градиент с инициалами и дату «В TheButcherID с». Это оригинальные градиент, окружности, шрифт Inter Variable, объёмный наклон `rotateX/rotateY` при движении курсора, блик под курсором и шиммер — всё как на сайте. Внутри карточки: **«Редактировать профиль»** — главная белая кнопка, открывает `{THE_BUTCHERID_URL}/app/profile` в браузере; **«Выйти»** — серая справа, при наведении подсвечивается красным. Клик по «Выйти» показывает предупреждение «Выйти из аккаунта?» с подтверждением (Отмена / Выйти); Esc или клик вне окна закрывают его. Если WebView2 недоступен, задан `THE_BUTCHER_DISABLE_WEBVIEW=1` или работает `--screenshot`, рисуется нативная карточка-заглушка в том же стиле (`profile_card_bg.png`). Прогресс и настройки MiStrike, а также переносимые настройки лаунчера синхронизируются с аккаунтом **полностью автоматически** (без кнопок «Сохранить»/«Загрузить»): при входе, при запуске лаунчера, при открытии раздела «Аккаунт» и после выхода из игры.
- **Перетаскивание окна за любое свободное место** — фон, карточки, сайдбар. Кнопки и поля ввода работают как обычно; при наведении кнопки и пункты меню затемняются полупрозрачным тёмным выделением.
- **Снег и гирлянда**: снегопад и гирлянда включены всегда — до конца зимы, без переключателя. На «Главной» снег ложится на плашку «Продолжить игру» и кнопку «Запустить»; в «Настройках», «Помощи» и «Аккаунте» — на карточки и плитки. Шапки снега волнистые, повторяют скругления углов, сметаются курсором (снежинки-крошки осыпаются) и снова наметаются. Гирлянда как в референсе: тонкий серый провод повторяющимися дугами от левого до правого края окна, тёмные патроны и глянцевые овальные лампочки (красные, жёлтые, зелёные, голубые, синие, фиолетовые, розовые, тёпло-белые) с периодическим миганием и лёгким свечением. Она целиком помещается в пустой верхней полосе окна и ничего не перекрывает. Счётчика до Нового года, праздничных надписей и строки «Настройки сохранены» нет.
- **Discord Rich Presence**: Application ID уже встроен; статус `TheButcherLauncher` и текущий экран / запуск игры в Discord. В шапке статус Discord не показывается — только переключатель и статус подключения в настройках.
- **Эффект запуска** (четыре ударные волны, 204 искры и короткая вспышка фона) срабатывает только на кнопке «Запустить».
- **Автосохранение** настроек в `%APPDATA%\TheButcherLauncher\settings.json`.
- **Переназначаемые горячие клавиши**: по умолчанию `Enter` — запуск, `1/2/3` — Главная / Настройки / Помощь, `4` — Аккаунт, `F1` — помощь, `Esc` — на главную. В «Помощи» нажмите на клавишу в карточке «Горячие клавиши» и введите новую (Esc — отмена; при совпадении клавиши меняются местами).

## Шрифты и иконки

- **Шрифт** — San Francisco (SF Pro Text / Display / Rounded, с кириллицей), файлы лежат в `assets/fonts/`.
- **Иконки** — открытые SVG из интернета, а не эмодзи:
  - [Lucide](https://lucide.dev) (ISC): дом, ползунки, помощь, play, папка, обновление, поиск, галочка, предупреждение, информация, крестик, стрелки, снежинка, искры, геймпад, троеточие, пользователь, выход и др.;
  - [Simple Icons](https://simpleicons.org) (CC0): логотипы Discord (Rich Presence), Google и Telegram (вход в аккаунт).
  - Исходники — в `assets/icons/*.svg`, сборка атласа — `py scripts\build_icon_atlas.py` → `assets/icons.png`.
- **Иконка приложения** — обновлённая: тёмно-сливовое матовое стекло с малиновой лентой и белой снежинкой. Исходник — `scripts/make_icon_svg.py` → `assets/icon.svg`; `powershell -File scripts\build_icon.ps1` собирает `assets/icon.ico` и `assets/icon_256.png` (мастер 1024 px через headless Chrome/Edge). Иконка встраивается в exe через `patch_resources` и показывается в сайдбаре.
- **Арт MiStrike** — присланная пастельная иллюстрация комнаты (`assets/mistrike_art.jpg`). Скрипт `py scripts\prepare_hero.py` делает из неё `assets/window_bg.png` (2048×1250, всё окно, тёмная сливовая вуаль под текстом и в шапке, скруглённые углы) и `assets/sidebar_glass.png` (та же область за сайдбаром, размытая по Гауссу на 24 px — подложка матового стекла сайдбара).

> SF Pro — проприетарный шрифт Apple. Для публичного релиза на GitHub юридически безопаснее заменить его на открытый аналог (Inter/Onest).

## Загрузка и обновление игры (Google Drive / update.json)

Лаунчер сам скачивает и устанавливает игру по манифесту `update.json` из ветки `main` этого репозитория:

`https://raw.githubusercontent.com/theogyrdima/TheButcherLauncher/main/update.json`

Формат `update.json`:

```json
{
  "version": "1.0.1",
  "gdrive_file_id": "FILE_ID_ИЗ_GOOGLE_DRIVE",
  "url": "",
  "file_name": "MiStrike-1.0.1.zip",
  "size": 0,
  "sha256": "",
  "notes": "Что нового"
}
```

- `gdrive_file_id` — ID файла из ссылки Google Drive `https://drive.google.com/file/d/<ID>/view`. Файл должен быть доступен «всем, у кого есть ссылка». Лаунчер сам обрабатывает страницу подтверждения Google Drive для больших файлов.
- `url` — необязательная прямая ссылка (Яндекс.Диск, свой хостинг и т.п.) — используется, если `gdrive_file_id` пуст или Google Drive не ответил.
- `size` — размер архива в байтах (для прогресс-бара; `0` — показывать скачанные МБ без процентов).
- `sha256` — необязательная контрольная сумма архива (лаунчер проверит после скачивания).

Как выпустить новую версию игры:
1. Упаковать `D:\MiStrikeBuild\MiStrikeRelease` в zip (файлы `MiStrike.exe`, `MiStrike_Data`, DLL — в корне архива; можно `Compress-Archive -Path D:\MiStrikeBuild\MiStrikeRelease\* -DestinationPath MiStrike-1.0.1.zip`).
2. Загрузить архив на Google Drive, открыть доступ по ссылке, скопировать ID файла.
3. Обновить `update.json` (версия, ID, размер, при желании SHA-256) и запушить в `main`.
4. В лаунчере: «…» → «Проверить наличие обновлений» (скачает и установит новую версию), либо кнопка «Скачать игру» на «Главной», если игра не установлена.

Скачивание идёт в фоне (`curl.exe`), распаковка — через `tar.exe` (или PowerShell `Expand-Archive`), установленная версия хранится в `%APPDATA%\TheButcherLauncher\installed_game.json`; после установки автоматически пересоздаётся резервная копия для «Восстановить».

## Звук кнопки «Запустить»

Единственный звук в лаунчере звучит при нажатии «Запустить» (и только когда кнопка запускает игру, а не скачивает её): это стартовый звук самой игры MiStrike — `Assets/HorrorGame/Resources/Shooter/Audio/Startup Logo.ogg` из заставки `ShooterStartupLogo` («The Butcher Studios» перед меню игры). Исходник лежит в `assets/sounds/launch.ogg`, скрипт `py scripts\prepare_sounds.py` (нужен `pip install soundfile numpy`) обрезает неслышимый хвост до 4,6 с, добавляет короткий фейд-ин и плавный фейд-аут, нормализует пик до 0.80 и сохраняет `assets/sounds/launch.wav` (16-бит PCM, стерео, 44.1 кГц). Лаунчер проигрывает его через `winmm.dll` (`PlaySound`, `src/audio.rs`) в отдельном потоке. Одновременно на «Запустить» срабатывает эффект запуска: четыре ударные волны, 204 искры четырёх цветов и короткая розово-белая вспышка фона (рисуется под интерфейсом, чтобы сайдбар, кнопка и текст оставались чёткими).

## Аккаунт и авторизация (TheButcherID)

Раздел «Аккаунт» — единый вход через **TheButcherID**. Лаунчер открывает браузер на `{THE_BUTCHERID_URL}/oauth/authorize` (по умолчанию `https://thebutcherid.thebutcherid.workers.dev`; переменная окружения `THE_BUTCHERID_URL` переопределяет адрес). На сайте TheButcherID пользователь входит через **Google** или **Telegram** (реальные провайдеры настраиваются на стороне сайта, лаунчеру их секреты не нужны) и подтверждает доступ приложению `TheButcherLauncher`.

Поток:
- Authorization Code + PKCE S256, loopback-redirect `http://127.0.0.1:47821/oauth/thebutcherid/callback` (порт меняется `THE_BUTCHER_OAUTH_PORT`);
- после подтверждения лаунчер обменивает код на `access_token` (1 час) и ротируемый `refresh_token` (90 дней) и получает профиль TheButcherID (`id tb_...`, имя, `@username`, email, `avatar_gradient`, список способов входа);
- профиль и токены хранятся в `%APPDATA%\TheButcherLauncher\account.json`; при истечении access-токена `src/cloud.rs` автоматически обновляет пару токенов; при каждом входе в лаунчер, при открытии раздела «Аккаунт» и после синхронизации профиль обновляется через `GET /api/client/me` (имя, `@username`, e-mail, `avatar_url`, `avatar_kind`, `avatar_gradient`, `created_at`, привязанные провайдеры); в HTML-карточке фото грузит сам WebView2 (при ошибке — градиент с инициалами), а для нативной заглушки фото аватара дополнительно скачивается в фоне через `curl.exe`, декодируется (`image` с JPEG) и рисуется круглым мешем;
- кнопка «Выйти» отзывает refresh-токен на сервере и удаляет `account.json`;
- кнопка «Редактировать профиль» открывает в браузере `{THE_BUTCHERID_URL}/app/profile`; имя, ник и цвет аватара меняются на сайте TheButcherID, после чего лаунчер подтягивает их к себе. В лаунчере аватар — это фото из Telegram (`avatar_url`, которое TheButcherID отдаёт OAuth-клиентам в `/oauth/token` и `/api/client/me`), а при его отсутствии — градиент из палитры сайта (`.avatar-g0`…`.avatar-g5`) с инициалами по тем же правилам, что и в TheButcherID. Для этого в бэкенде TheButcherID (репозиторий `thebutcherid`, `clientAccountPayload` в `worker/index.js` и `server/index.js`) добавлено поле `avatar_url` (коммит `6c8dd3a`, Worker задеплоен).

### Встроенная HTML-карточка профиля (WebView2)

- **Разметка и стили** — `assets/profile_card.html`: точная разметка `.id-hero` с сайта (`.id-hero-bg`, декоративные окружности, `.id-hero-sheen`, `.id-hero-glare`, строки brand/status/person/bottom) и оригинальные правила из CSS сайта (тёмная тема, синий акцент `data-accent="blue"`, `.avatar-g0`…`.avatar-g5`), без мобильных media-query и без отключения анимаций при `prefers-reduced-motion`. Шрифт Inter Variable (файлы `assets/fonts/web/inter-cyrillic*.woff2`, `inter-latin.woff2` с сайта, SIL OFL) вшивается в HTML как base64 в `@font-face`. Внизу скрипт повторяет сайтовую математику наклона (`rx = (0.5 - y) * 8`, `ry = (x - 0.5) * 11`, `--mx/--my` для блика), обновляет DOM в `window.__tbSetProfile(json)` и отправляет IPC-сообщения `ready`, `edit`, `logout`, `key:<клавиша>`.
- **Окно WebView2** — `src/profile_webview.rs` (crate `wry`, только Windows). Создаётся лениво при первом показе подписанной карточки на странице «Аккаунт», как прозрачный дочерний элемент главного окна поверх прямоугольника карточки с прозрачными полями 32 px по бокам и 24 px сверху/снизу (чтобы наклон и тень не обрезались). `DefaultBackgroundColor` прозрачный, фон страницы полностью прозрачный, сама карточка появляется с fade-in после получения профиля. Профиль WebView2 хранится в `%LOCALAPPDATA%\TheButcherLauncher\webview2` (не рядом с exe). Отключены контекстное меню, автозаполнение и браузерные горячие клавиши; масштаб/прокрутка не нужны (`overflow: hidden`).
- **Связь с лаунчером** — `LauncherApp::pump_profile_webview` забирает IPC-события: `edit` → `open_profile_editor()`, `logout` → нативный диалог подтверждения (`logout_confirm_open`), `key:…` → те же действия, что у горячих клавиш (1–4, Esc и т. д.). Пока диалог открыт, WebView2 скрыт (нативный модал рисуется поверх нативной заглушки), после отмены возвращается с задержкой в два кадра — иначе прозрачные поля WebView2 успевают захватить пиксели модального окна из предыдущего кадра. При переходе на другую страницу, входе/выходе, сворачивании и открытии меню «…» WebView2 скрывается.
- **Заглушка** — та же карточка, нарисованная вручную в `src/views/account.rs` (фон `assets/profile_card_bg.png`, скрипт `scripts/prepare_profile_card.py`). Используется при `--screenshot` (кадр OpenGL не включает дочерние HWND), при `THE_BUTCHER_DISABLE_WEBVIEW=1` и если WebView2 Runtime не установлен/не создался; в этом случае остаются рабочими и preview-флаги `THE_BUTCHER_CARD_HOVER_PREVIEW`, `THE_BUTCHER_LOGOUT_HOVER_PREVIEW`.

Старые профили (вход напрямую через Google/Telegram и Firebase) больше не загружаются — при первом запуске нужно войти через TheButcherID заново. Устаревший код Google/Telegram/Firebase оставлен в `src/account.rs` и `src/firebase.rs` только для прежних юнит-тестов и обратной совместимости форматов.

## Сохранение прогресса и настроек в аккаунте TheButcherID

Облачное хранилище — документы TheButcherID (`GET/PUT /api/client/data/{key}` с `Authorization: Bearer <access_token>`), код в `src/cloud.rs`:

- **`mistrike`** — снимок ключа реестра `HKCU\Software\MiStrike\MiStrike` (монеты, скины, промокоды, настройки игры). Экспорт в `.reg` кодируется в Base64, к payload добавляются `format`, `size` и `sha256`; при загрузке контрольная сумма проверяется. Для экспорта/импорта реестра используются существующие `export_progress()` / `import_progress()`.
- **`launcher.settings`** — переносимые настройки лаунчера: `after_launch`, `launch_args`, `hotkeys`, `discord_rpc`. `game_path` не синхронизируется и остаётся локальным для каждого ПК.

Синхронизация полностью автоматическая — кнопок «Сохранить»/«Загрузить» в интерфейсе нет:
- **При входе в аккаунт, при запуске лаунчера с сохранённым профилем и при открытии раздела «Аккаунт» (`ProgressOp::AutoLink`):** профиль обновляется через `/api/client/me`; для прогресса сравниваются локальный и облачный снимки — если содержимое совпадает, ничего не происходит; если отличается, побеждает более новый по времени (время последней записи ключа реестра MiStrike против `updated_at` облачного документа): более новый локальный прогресс выгружается, более новый облачный — импортируется в реестр. При конфликте версий (`409`) берётся облачная копия. Настройки `launcher.settings` синхронизируются так же: сравнивается содержимое, при расхождении побеждает более новый `settings.json` или облачный документ.
- **При выходе из игры (`ProgressOp::Upload`):** локальный прогресс и настройки сразу сохраняются в аккаунт.

Лимит одного документа — 1,5 МБ. Ошибки сервера, конфликты версий и истёкшие токены показываются в статусной строке карточки; обновлённые токены сохраняются в `account.json` даже при неудачной операции.

Проверка без реального сервера: тесты `cloud::tests::*` (mock-сервер, автоповтор после 401, конфликт версий, roundtrip настроек и прогресса).

## Discord Rich Presence

Application ID **`1586770905374392382`** уже встроен в лаунчер — ничего вводить не нужно.
Просто включите переключатель «Discord Rich Presence» в настройках и запустите Discord: статус появится автоматически, лаунчер сам переподключается.

В статусе: `TheButcherLauncher` и строка состояния — «Главная · готов к запуску», «Настройки · настраивает запуск», «Помощь · изучает лаунчер», «Аккаунт · профиль TheButcher», «Запускает MiStrike…», «Играет в MiStrike» (с таймером).

## Публикация на GitHub

В репозитории уже есть `.gitignore` и workflow `.github/workflows/build.yml`:

```powershell
git init
git add .
git commit -m "TheButcherLauncher 0.1.0"
git branch -M main
git remote add origin https://github.com/<ваш-аккаунт>/<репозиторий>.git
git push -u origin main

git tag v0.1.0
git push origin v0.1.0
```

На `windows-latest` workflow собирает release, встраивает иконку/манифест/версию и прикрепляет `TheButcherLauncher.exe` к GitHub Release. Файлы самой игры можно выложить в GitHub Releases (до 2 ГБ на файл); для автозагрузки/автообновления нужен отдельный загрузчик по манифесту.

## Сборка вручную

Нужны Rust (MSVC) и Windows SDK (`link.exe`, `kernel32.lib`, `ucrt.lib` и т. д.); для HTML-карточки профиля — WebView2 Runtime (входит в Windows 10/11; без него работает нативная заглушка).

```powershell
cargo build --release
cargo run --release --example patch_resources -- target\release\TheButcherLauncher.exe assets\icon_256.png
Copy-Item target\release\TheButcherLauncher.exe .\TheButcherLauncher.exe -Force
```

Пересборка ассетов (по желанию):

```powershell
py scripts\prepare_hero.py        # window_bg.png + sidebar_glass.png из assets\mistrike_art.jpg (pillow, numpy)
py scripts\build_icon_atlas.py    # icons.png из assets/icons/*.svg (Chrome/Edge + pillow)
py scripts\make_icon_svg.py       # assets/icon.svg (снежинка + малиновая лента)
powershell -File scripts\build_icon.ps1   # icon.ico + icon_256.png
py scripts\prepare_sounds.py      # launch.wav из assets\sounds\launch.ogg (soundfile, numpy)
py scripts\prepare_profile_card.py # profile_card_bg.png — фон нативной карточки-заглушки в стиле TheButcherID (pillow, numpy)
```

## Сервисные флаги

```text
TheButcherLauncher.exe --screenshot <файл.png> [--page home|settings|help|account]
                       [--demo running|starting|missing|toast-ok|toast-error|toast-info]
                       [--time <секунды>] [--frames <кадров>]
```

В режиме `--screenshot` пользовательские настройки не изменяются.

Флаги для скриншотов и тестов: `THE_BUTCHER_ACCOUNT_PREVIEW=signed_in|waiting|ready` (старые значения `signed_in_google`, `waiting_telegram` и т. п. поддерживаются как синонимы и показывают состояние входа TheButcherID; пусто — экран входа); `THE_BUTCHER_PARALLAX_PREVIEW=0.85,-0.55` — зафиксировать наклон 3D-фона на «Главной» для скриншота; `THE_BUTCHER_AVATAR_PREVIEW=<url>` — подставить URL фото аватара в preview-профиле для проверки загрузки (работает и в HTML-карточке, и в заглушке); `THE_BUTCHER_DISABLE_WEBVIEW=1` — не создавать WebView2, всегда рисовать нативную карточку-заглушку (её же использует `--screenshot`); `THE_BUTCHER_CARD_HOVER_PREVIEW=1` — для заглушки: показать карточку в состоянии наведения (блик/шиммер); `THE_BUTCHER_LOGOUT_HOVER_PREVIEW=1` — для заглушки: показать серую кнопку «Выйти» под красной подсветкой; `THE_BUTCHER_LOGOUT_PREVIEW=1` — открыть предупреждение о выходе; `THE_BUTCHERID_URL` — адрес TheButcherID (по умолчанию `https://thebutcherid.thebutcherid.workers.dev`); `THE_BUTCHER_OAUTH_PORT` — порт локального loopback-сервера (по умолчанию 47821); `THE_BUTCHER_OAUTH_SKIP_BROWSER=1` — не открывать браузер (используется автотестами).

## Структура

```text
src/
  main.rs      — точка входа, viewport, CLI
  app.rs       — состояние, запуск и мониторинг MiStrike, горячие клавиши, Discord, текстуры
  settings.rs  — настройки, проверка пути, аргументы, автопоиск
  discord.rs   — Discord IPC клиент (named pipe, переподключение, SET_ACTIVITY)
  acrylic.rs   — акриловое размытие фона за окном + скруглённая оконная область (Windows 10/11)
  audio.rs     — звук кнопки «Запустить» из игры (winmm PlaySound, assets/sounds/launch.wav)
  account.rs   — вход через TheButcherID (OAuth 2.0 loopback + PKCE), профиль (имя, @username, avatar_url, avatar_gradient, created_at) и токены в account.json
  profile_webview.rs — встроенная HTML-карточка профиля TheButcherID в прозрачном WebView2 (wry): ленивое создание, IPC edit/logout/key, профиль в %LOCALAPPDATA%\TheButcherLauncher\webview2
  cloud.rs     — облако TheButcherID: документы mistrike и launcher.settings, профиль /api/client/me (имя, ник, avatar_url, avatar_gradient, created_at), автообновление токенов, экспорт/импорт реестра и время записи ключа
  firebase.rs  — устаревшая интеграция Firebase (оставлена для старых тестов), экспорт/импорт реестра
  game_backup.rs — фоновая резервная копия файлов игры и восстановление по манифесту
  snow.rs      — снег на панелях: наметание, волнистые шапки, сметание курсором
  theme.rs     — зимняя палитра, акценты #BD1252 / белый, шрифты SF Pro
  fx.rs        — падающий снег, гирлянда, эффект запуска
  icons.rs     — атлас SVG-иконок и фирменный знак
  widgets.rs   — кнопки, поля ввода, карточки-опции, переключатели, клавиши
  views/       — chrome (сайдбар/шапка/тосты), home, settings, help, account
assets/        — mistrike_art.jpg, window_bg.png, sidebar_glass.png, menu_glass.png, profile_card.html + fonts/web/inter-*.woff2 (HTML-карточка профиля), profile_card_bg.png (заглушка), sounds/launch.ogg+wav, icons.png + icons/*.svg, шрифты SF, иконка приложения
examples/      — patch_resources.rs (иконка, манифест, версия exe)
tests_data/    — тестовый RS256-вектор Telegram id_token для юнит-тестов
scripts/       — prepare_hero.py, prepare_profile_card.py, prepare_sounds.py, build_icon_atlas.py, make_icon_svg.py, build_icon.ps1
docs/oauth/telegram-callback.html — HTTPS-ретранслятор Telegram OIDC (GitHub Pages)
docs/screenshots — скриншоты интерфейса
.github/workflows/build.yml — сборка и релиз на GitHub Actions
```

## Скриншоты

| Аккаунт (вход выполнен) | Аккаунт (вход) |
| --- | --- |
| ![Аккаунт](docs/screenshots/account.png) | ![Вход в аккаунт](docs/screenshots/account_signin.png) |

| Настройки | Помощь |
| --- | --- |
| ![Настройки](docs/screenshots/settings.png) | ![Помощь](docs/screenshots/help.png) |

| Игра запущена |
| --- |
| ![Запущенная игра](docs/screenshots/running.png) |
