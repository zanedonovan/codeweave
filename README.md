# SpannerCG, самостоятельный Rust-порт

Локальный или командный граф кода для coding-агентов. Один Rust-бинарник `spannercg` индексирует исходники и обслуживает **read-only MCP**. База SQLite с FTS5, без Google Cloud, Spanner/Omni, Docker, Node.js, внешних моделей и API-ключей. Это самостоятельная реализация, **не официальный продукт Google и не полная замена upstream 1:1**.

Основа: [cloudspannerecosystem/spannercg, ревизия 0be8aa4](https://github.com/cloudspannerecosystem/spannercg/tree/0be8aa41994daa80a3f2262bed4c6ff12dc4494b), MIT. Парсеры исходного `codegraph-kernel` уже были написаны на Rust. Они адаптированы к нативной библиотеке вместо Node/N-API. Граф, хранение, индексирование, запросы, CLI и обслуживающий слой здесь реализованы на Rust. Сохранены [лицензия](LICENSE) и лицензии включённых грамматик.

## Локальный запуск

Для сборки нужны Rust/Cargo (проверено на Linux x86_64 с Rust 1.100.1), C/C++ toolchain и доступ к публичным зависимостям при первой сборке. В runtime внешние службы не требуются.

```sh
cargo build --locked --release -p spannercg
BIN="$PWD/target/release/spannercg"
export SPANNERCG_DB="$HOME/.local/share/codegraph/team.sqlite3"

"$BIN" setup
"$BIN" census /path/to/checkout
"$BIN" index /path/to/checkout --repo acme/payments --store-source
"$BIN" repos
"$BIN" explore "processPayment" --repo acme/payments
"$BIN" callers processPayment --repo acme/payments
"$BIN" impact processPayment --depth 3 --repo acme/payments
"$BIN" affected src/payments.ts --repo acme/payments
"$BIN" node --file src/payments.ts --offset 10 --limit 20 --repo acme/payments
"$BIN" sync /path/to/checkout --repo acme/payments --store-source
```

Команды возвращают JSON. `--db FILE` переопределяет `SPANNERCG_DB`; если оба не заданы, используется `.spannercg/index.sqlite3` в текущем рабочем каталоге. В нескольких checkout передавайте **один и тот же абсолютный путь** к базе. Вместо `--repo` для записи можно добавить в корень репозитория `spannercg.json`:

```json
{"repoId":"acme/payments","exclude":["**/__fixtures__/**","generated/**"]}
```

`index` и `sync` перечитывают и хешируют входные файлы, повторно используют неизменившиеся результаты извлечения и атомарно публикуют снимок, включая удаления. Это не live-watcher и не обещание, что все операции пропорциональны числу правок. Публикацию запускайте после merge/CI. Если выбрали хранить полный исходный текст, повторяйте `--store-source` при следующей публикации. Без флага остаются имена, сигнатуры, документация и связи: это **тоже конфиденциальные данные**. Удаление строк из индекса не гарантирует безопасного стирания файлов БД, журналов и резервных копий.

**Точная привязка.** Если компилятор уже подготовил SCIP protobuf на том же checkout, передайте `--scip path/to/index.scip` и повторите опцию для другого toolchain. Сам индексатор не запускает сборки проекта. Без SCIP алгоритм использует консервативные структурные/импортные эвристики; неоднозначные ссылки могут остаться нерешёнными. Глобальные compiler symbol IDs позволяют связывать опубликованные репозитории в одной базе. Для повторной публикации передавайте актуальные полные SCIP-артефакты. Снятие защиты покрытия через `--no-scip-guard` понижает достоверность и требует осознанного решения.

## Подключить агента

```sh
"$BIN" --db "$SPANNERCG_DB" --repo acme/payments client-config --client codex
"$BIN" --db "$SPANNERCG_DB" --repo acme/payments client-config --client claude
"$BIN" --db "$SPANNERCG_DB" --repo acme/payments client-config --client antigravity
```

Команда **показывает** конфигурацию с абсолютным путём к текущему бинарнику и базе, а не изменяет настройки. Форма для Codex:

```toml
[mcp_servers.spannercg]
command = "/absolute/path/to/spannercg"
args = ["--db", "/absolute/path/to/team.sqlite3", "--repo", "acme/payments", "serve", "--mcp"]
```

Для Claude Code и Antigravity используются соответствующие JSON-конфиги `mcpServers` с теми же `command` и `args`. Автоматическая установка плагина или запуск конкретного коммерческого клиента не требуются для тестов MCP и здесь не подтверждались.

По умолчанию опубликован только `spannercg_explore`, как в оригинале. Для явного разрешения других инструментов добавьте `--tools explore,node,callers` или `--tools all` к `serve`; также поддерживается `SPANNERCG_MCP_TOOLS`. Список и разрешение вызова проверяются одинаково. Реализованы upstream-имена `explore`, `search`, `callers`, `callees`, `impact`, `node`, `status`, `files`, `list_repos` с префиксом `spannercg_`. Результат MCP — текст с JSON. В отличие от оригинального форматтера **это снимок, а не текущие байты рабочего дерева**. `repo` задаёт ID из базы; если репозиториев несколько и нет default, нужно выбрать явно. `projectPath` не открывает произвольный файл: локально допустима привязка к доверенным `--project-root` и `--repo`, по HTTP используйте ID.

## Общий индекс без собственного checkout у читателя

На одной машине храните SQLite на локальном диске и обновляйте через локальный CLI. Другие машины обращаются **по MCP**, а не открывают SQLite через сетевую файловую систему.

```sh
# На сервере: создайте файл со случайным 256-битным токеном в приватном каталоге.
(umask 077; openssl rand -hex 32 > reader.token)
"$BIN" --db "$SPANNERCG_DB" http --listen 127.0.0.1:7317 --token-file reader.token --tools all --dashboard
# На компьютере разработчика (используйте свой SSH-хост):
ssh -N -L 7317:127.0.0.1:7317 graph-host
```

Передайте токен разрешённому читателю по вашему каналу секретов. При наличии нативного HTTP MCP подключитесь к `http://127.0.0.1:7317/mcp` внутри SSH-туннеля с `Authorization: Bearer …`. Для stdio-клиента задайте команду `spannercg` и аргументы `["connect","--url","http://127.0.0.1:7317/mcp","--token-file","/private/reader.token"]`. Этот адаптер не скачивает БД и не требует репозиторий. Он также поддерживает HTTPS с проверкой сертификата и без редиректов за самостоятельно настроенным TLS reverse proxy. Прямой незашифрованный HTTP разрешён только на loopback IP. В браузере по `/dashboard` доступна сводка и поиск; пользователь `reader`, пароль — из файла токена. Панель выключена без `--dashboard`; также доступна команда `status --dashboard --token-file reader.token`.

**Граница доступа — одна физическая база и один процесс, а не `--repo`.** Токен сервера разрешает чтение *всех* репозиториев в его БД и связей между ними. Нет OAuth/IAM и отдельных ACL внутри БД. Для разных команд/допусков запускайте отдельные процессы с разными базами, портами и токенами; не индексируйте закрытый репозиторий в базу более широкой группы. В сетевом протоколе нет публикации, удаления или произвольного чтения путей. Реализован stateless JSON-режим MCP по HTTP, но не SSE, клиентские сессии, push или OAuth discovery. Меняйте токен с перезапуском сервера. Это не multi-tenant облачная служба с HA.

## Покрытие и проверка

* Нативное ядро: 20 режимов — TypeScript/TSX, JavaScript/JSX, Python, Go, Rust, Java, C, C++, C#, Ruby, PHP, Swift, Kotlin, R, Lua, Luau, Scala, Dart. Режимы не равны числу уникальных языков. Не перенесены все TypeScript/WASM fallback оригинала: в частности, Vue/Svelte/Astro, Nix, Terraform, COBOL/VB.NET и ряд framework-specific синтезаторов не имеют полной функциональной паритетности. Смотрите фактические `languages` и пропуски в census.
* Сырые `calls`, зависимости, текстовые ссылки и предполагаемые вызовы различаются. `impact`/ `affected` — ограниченный обход **проиндексированных** зависимостей, не прогноз поломки. Reflection, конфигурационное связывание, DI и неполное SCIP-покрытие могут скрывать настоящие связи. Отрицательный ответ не заменяет запуск тестов.
* [Проверки на зафиксированном корпусе](verification/) содержат состав выборки, сравнение графов и измерения. Совпадение структурных узлов не доказывает совпадение всех рёбер, ранжирования и результатов агента. Процент экономии входных токенов или вызовов для этой реализации не замерялся.
* Не входят Spanner/GCP/IAM/Terraform, upstream daemon/hot-reload/watcher, автопереписывание настроек агентов и автообновление бинарника. Масштаб, отказоустойчивость крупных монорепозиториев и runtime других ОС отдельно не квалифицированы. Upstream SQL-файлы/базы **не** заявлены как совместимые с новой схемой; переиндексируйте исходники.

```sh
cargo test --locked --workspace
cargo build --locked -p spannercg
python3 crates/cli/tests/smoke_http.py target/debug/spannercg
```

Последняя команда создаёт временный репозиторий, БД и токен, запускает реальный loopback-сервер и второй процесс MCP bridge, проверяет отказ с неверным bearer, выдачу исходника через `explore` и HTML-панель, затем останавливает сервер. Никаких внешних сервисов и персональных рабочих данных.

