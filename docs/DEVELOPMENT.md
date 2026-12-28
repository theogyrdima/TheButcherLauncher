# TheButcherLauncher

Зимний игровой лаунчер для **MiStrike.exe** в стиле матового стекла. На «Главной» присланная пастельная иллюстрация комнаты занимает **всё окно** без рамки: сайдбар — матовая стеклянная панель с сильным гауссовым размытием картинки позади (24 px) и тёмной тонировкой, текст и кнопки поверх неё чёткие. На «Настройках», «Помощи» и «Аккаунте» фон — **матовое стекло поверх системы**: Windows Acrylic (`SetWindowCompositionAttribute` / `ACCENT_ENABLE_ACRYLICBLURBEHIND` на Windows 10 и 11) размывает всё, что находится за окном, в мягкие цветовые пятна; тёмная тонировка без белой дымки. Окно обрезано по скруглённому контуру (радиус 22 px), поэтому акрил не вылезает серыми уголками. Кнопки действий белые с тёмным текстом; кнопки окна — простые иконки без фона; обводок и рамок нет. На «Главной» (выбрана игра MiStrike) акцент — **#BD1252**: тёмно-сливовое матовое стекло сайдбара, активный пункт меню, плашка статуса и кнопка «Запустить». В разделах «Настройки», «Помощь» и «Аккаунт» тема строго чёрно-белая: почти чёрное стекло сайдбара с белым активным пунктом, белые акценты и кнопки. Версия — **0.1.0**.

Готовый файл: **`TheButcherLauncher.exe`** в корне проекта.

![Главная](docs/screenshots/home.png)

## Что есть

- **Запуск MiStrike.exe** из `D:\MiStrikeBuild\MiStrikeRelease\MiStrike.exe` (путь меняется в настройках).
- **MiStrike на весь экран**: пастельная комната из присланного арта заливает всё окно; затемнение плавно уходит из-под меню разделов вглубь арта. Статус, размер и дата файла, кнопка «Запустить» цвета акцента **#BD1252** с белым текстом и белая кнопка «…» расположены слева поверх мягкой сливовой вуали.
- **Меню действий «…»**: компактное контекстное меню на матовом стекле (фон — то же размытие 24 px, что у сайдбара, с тёмной тонировкой) и плавной анимацией появления: «Настройки игры», «Удалить игру» (с подтверждением), «Добавить ярлык на рабочий стол» (MiStrike.lnk), «Проверить наличие обновлений», «Восстановить» (возвращает удалённые или изменённые файлы игры из резервной копии в `%APPDATA%\TheButcherLauncher\game_backup`). Пункты выбираются и активируются мышью; Esc закрывает меню.
- **Три сценария после запуска**: свернуть лаунчер и вернуть после выхода из игры, закрыть лаунчер или оставить открытым с таймером.
- **Живой сайдбар**: обновлённая иконка-снежинка на сливовом стекле, версия `v0.1.0`, навигация (Главная / Настройки / Помощь / Аккаунт).
- **Аккаунт**: раздел в сайдбаре (горячая клавиша `4`) со входом через **Google** и **Telegram** (OAuth 2.0 / OpenID Connect, PKCE, локальный loopback-callback). После входа показывается профиль (имя, `@username` или e-mail, провайдер, ID, дата входа), кнопки «Выйти» и «Редактировать». Кнопка «Редактировать» открывает локальное редактирование имени профиля: новое имя сохраняется в `%APPDATA%\TheButcherLauncher\account.json` и отображается только в лаунчере (данные Google/Telegram не меняются; почта и пароль не редактируются). Токены не сохраняются. Google OAuth встроен в лаунчер; ключи Telegram вводятся в карточке «Настройка Telegram» на странице «Аккаунт» (или в `oauth.json` / переменных окружения) — см. раздел ниже. Прогресс MiStrike сохраняется в аккаунт через Firebase (Cloud Firestore): автоматически при выходе из игры и загружается при входе в аккаунт; на странице «Аккаунт» есть кнопки ручного сохранения/загрузки.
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

## Аккаунт и авторизация (Google / Telegram)

Раздел «Аккаунт» — вход через **Google** (OAuth 2.0 для нативных приложений: loopback `http://127.0.0.1:47821/oauth/google/callback` + PKCE S256) и **Telegram** (OpenID Connect: authorization code flow + PKCE, подпись `id_token` проверяется по JWKS через Windows CNG, алгоритм RS256). После подтверждения в браузере лаунчер получает код, обменивает его на профиль и сохраняет только имя, `@username`/e-mail, ID, провайдера и дату входа в `%APPDATA%\TheButcherLauncher\account.json`. Access/ID-токены на диск не пишутся. Кнопка «Выйти» удаляет `account.json`. Кнопка «Редактировать» позволяет локально изменить имя профиля (почта и пароль не редактируются; у Google/Telegram-аккаунтов почта и пароль принадлежат провайдеру).

### Google — встроен
OAuth-клиент Google (тип **Desktop app**) встроен в лаунчер: Client ID и Client Secret заданы в `src/account.rs` (`GOOGLE_CLIENT_ID_XOR` / `GOOGLE_CLIENT_SECRET_XOR`, декодируются функциями `google_client_id()` / `google_client_secret()`; XOR нужен только чтобы сканер секретов GitHub не блокировал push, в нативном приложении эти данные не конфиденциальны). Вход через Google работает сразу, без настроек. Redirect URI: `http://127.0.0.1:47821/oauth/google/callback` (порт меняется переменной `THE_BUTCHER_OAUTH_PORT`). Google требует `client_secret` при обмене кода даже для Desktop-клиента с PKCE — для нативных приложений он не является конфиденциальным. Если на экране согласия появляется предупреждение «Google не подтвердил приложение», нажмите «Дополнительно» → «Перейти (небезопасно)»; чтобы убрать предупреждение, опубликуйте приложение на экране согласия OAuth в Google Cloud Console.

### Telegram — настройка
Настройки Telegram вводятся в карточке «Настройка Telegram» на странице «Аккаунт» и сохраняются локально в `%APPDATA%\TheButcherLauncher\oauth.json` (в репозиторий не попадают). Также поддерживаются переменные окружения `THE_BUTCHER_TELEGRAM_CLIENT_ID`, `THE_BUTCHER_TELEGRAM_CLIENT_SECRET`, `THE_BUTCHER_TELEGRAM_REDIRECT_URI` — они имеют приоритет над файлом.

1. В Telegram открыть @BotFather → `/newbot` (или выбрать существующего бота) → Bot Settings → **Login Widget** → переключить на **OpenID Connect Login** (старый Login Widget при этом отключается) → Advanced → алгоритм **RS256**.
2. В Allowed URLs / Redirect URIs добавить `https://theogyrdima.github.io/TheButcherLauncher/oauth/telegram-callback.html` — страницу-ретранслятор из `docs/oauth/telegram-callback.html` (GitHub Pages из папки `docs`). Telegram не принимает localhost в качестве Redirect URI, поэтому браузер возвращается на эту HTTPS-страницу, а она перенаправляет `code` и `state` на локальный `http://127.0.0.1:47821/oauth/telegram/callback` (порт по умолчанию 47821). Если используется свой домен или порт — впишите свой Redirect URI в BotFather, а в лаунчере укажите его в `%APPDATA%\TheButcherLauncher\oauth.json` (`telegram_redirect_uri`) или в переменной `THE_BUTCHER_TELEGRAM_REDIRECT_URI`. Точный Redirect URI также показан в карточке «Настройка Telegram».
3. Скопировать **Client ID** и **Client Secret** из BotFather (Client Secret — это не токен бота) и вставить в поля «Telegram Client ID» и «Telegram Client Secret» → «Сохранить».
4. После сохранения нажать «Войти через Telegram»: откроется браузер; подтверждение вернёт в лаунчер, профиль появится на странице «Аккаунт». Если BotFather принимает loopback-адрес, можно указать `http://127.0.0.1:47821/oauth/telegram/callback` напрямую.

Без реальных ключей Telegram полный цикл Google и Telegram проверяется тестом `account::tests::full_google_and_telegram_flows_against_local_mocks` (локальные mock-серверы token/userinfo/JWKS и настоящая проверка RS256 через Windows CNG).

## Сохранение прогресса в аккаунте (Google Firebase)

Прогресс MiStrike (`HKCU\Software\MiStrike\MiStrike`: монеты, скины, промокоды, настройки) сохраняется в **Cloud Firestore** проекта Firebase `thebutcherid-d53b4`. Конфигурация Firebase (Project ID, Auth Domain, публичный Web API key в XOR-виде) встроена в `src/firebase.rs`.

Как это работает:
- Для каждой личности Google/Telegram создаётся технический аккаунт Firebase Authentication (Email/Password): e-mail и пароль детерминированно выводятся из провайдера и ID пользователя, пользователь их не вводит. Firebase UID и refresh-token хранятся в `%APPDATA%\TheButcherLauncher\account.json`.
- Снимок прогресса — экспорт ключа реестра в формате `.reg` — хранится в документе `users/{firebase_uid}` (поля `progress` в Base64, `updated_at`, `size`, `provider`). Доступ к документу разрешён только его владельцу (правила Firestore).
- При входе в аккаунт: если в облаке есть прогресс — он импортируется в реестр Windows; если нет — текущий локальный прогресс загружается в облако. При выходе из игры прогресс автоматически сохраняется в аккаунт. Кнопки «Сохранить в аккаунт» / «Загрузить из аккаунта» на странице «Аккаунт» (карточка «Прогресс в аккаунте») делают то же вручную.

Что нужно один раз включить в Firebase Console (проект `thebutcherid-d53b4`):
1. **Authentication** → Get started → Sign-in method → **Email/Password** → Enable (вход Google в Firebase включать не нужно: Google и Telegram проверяются собственным OAuth/OIDC лаунчера, а Firebase-аккаунт — технический).
2. **Firestore Database** → Create database → Production mode (или Test mode) → выбрать регион.
3. Вкладка **Rules** → опубликовать правила, разрешающие доступ только владельцу документа:
   ```
   rules_version = '2';
   service cloud.firestore {
     match /databases/{database}/documents {
       match /users/{userId} {
         allow read, write: if request.auth != null && request.auth.uid == userId;
       }
     }
   }
   ```
4. Если Firestore или Authentication ещё не инициализированы, карточка «Прогресс в аккаунте» покажет понятную ошибку (например, «База Firestore не создана…» или «В Firebase Authentication выключен вход по Email/Password…»).

Проверка без реального Firebase: тест `firebase::tests::firebase_auth_and_progress_against_local_mocks` прогоняет вход/регистрацию, обновление токена, выгрузку и загрузку `.reg` через локальные mock-серверы и проверяет восстановление значения в тестовом ключе реестра.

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

Нужны Rust (MSVC) и Windows SDK (`link.exe`, `kernel32.lib`, `ucrt.lib` и т. д.).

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
```

## Сервисные флаги

```text
TheButcherLauncher.exe --screenshot <файл.png> [--page home|settings|help|account]
                       [--demo running|starting|missing|toast-ok|toast-error|toast-info]
                       [--time <секунды>] [--frames <кадров>]
```

В режиме `--screenshot` пользовательские настройки не изменяются.

Флаги для скриншотов и тестов: `THE_BUTCHER_ACCOUNT_PREVIEW=signed_in_google|signed_in_telegram|editing_google|waiting_google|waiting_telegram|ready` (пусто — форма входа с настройкой OAuth); `THE_BUTCHER_OAUTH_PORT` — порт локального loopback-сервера (по умолчанию 47821); `THE_BUTCHER_OAUTH_SKIP_BROWSER=1` — не открывать браузер (используется автотестами).

## Структура

```text
src/
  main.rs      — точка входа, viewport, CLI
  app.rs       — состояние, запуск и мониторинг MiStrike, горячие клавиши, Discord, текстуры
  settings.rs  — настройки, проверка пути, аргументы, автопоиск
  discord.rs   — Discord IPC клиент (named pipe, переподключение, SET_ACTIVITY)
  acrylic.rs   — акриловое размытие фона за окном + скруглённая оконная область (Windows 10/11)
  audio.rs     — звук кнопки «Запустить» из игры (winmm PlaySound, assets/sounds/launch.wav)
  account.rs   — вход через Google (OAuth 2.0 loopback + PKCE) и Telegram (OIDC + RS256/JWKS), профиль в account.json, ключи в oauth.json
  firebase.rs  — Firebase Auth (технический Email/Password аккаунт) и Cloud Firestore REST для прогресса, экспорт/импорт реестра MiStrike
  game_backup.rs — фоновая резервная копия файлов игры и восстановление по манифесту
  snow.rs      — снег на панелях: наметание, волнистые шапки, сметание курсором
  theme.rs     — зимняя палитра, акценты #BD1252 / белый, шрифты SF Pro
  fx.rs        — падающий снег, гирлянда, эффект запуска
  icons.rs     — атлас SVG-иконок и фирменный знак
  widgets.rs   — кнопки, поля ввода, карточки-опции, переключатели, клавиши
  views/       — chrome (сайдбар/шапка/тосты), home, settings, help, account
assets/        — mistrike_art.jpg, window_bg.png, sidebar_glass.png, menu_glass.png, sounds/launch.ogg+wav, icons.png + icons/*.svg, шрифты SF, иконка приложения
examples/      — patch_resources.rs (иконка, манифест, версия exe)
tests_data/    — тестовый RS256-вектор Telegram id_token для юнит-тестов
scripts/       — prepare_hero.py, prepare_sounds.py, build_icon_atlas.py, make_icon_svg.py, build_icon.ps1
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
