#!/usr/bin/env bash
# ==============================================================================
#                    ⚡ OKUPO + FINIT — SCRIPT SYSADMIN ⚡
#         Instalación, control, diagnóstico y utilidades (Debian / Fedora)
# ==============================================================================

set -Eeuo pipefail

# ==============================================================================
# 1. RESOLUCIÓN DE RUTAS Y CONFIGURACIÓN
# ==============================================================================
resolve_script_dir() {
    local src="${BASH_SOURCE[0]}"
    if command -v readlink >/dev/null 2>&1; then
        src="$(readlink -f "$src" 2>/dev/null || echo "$src")"
    fi
    cd "$(dirname "$src")" && pwd
}

SCRIPT_DIR="$(resolve_script_dir)"
if [[ -n "${OKUPO_FINIT_DIR:-}" ]]; then
    DIR_FINITE="$OKUPO_FINIT_DIR"
    PROJECTS_DIR="${OKUPO_ROOT_DIR:-$(dirname "$DIR_FINITE")}"
elif [[ -f "${SCRIPT_DIR}/Cargo.toml" ]]; then
    DIR_FINITE="$SCRIPT_DIR"
    PROJECTS_DIR="${OKUPO_ROOT_DIR:-$(dirname "$DIR_FINITE")}"
else
    # Ejecución standalone (script enviado suelto fuera de finit/)
    PROJECTS_DIR="${OKUPO_ROOT_DIR:-${HOME}/okupo}"
    DIR_FINITE="${PROJECTS_DIR}/finit"
fi
DIR_FRONT="${OKUPO_FRONT_DIR:-${PROJECTS_DIR}/okupo}"
PIDS_DIR="${OKUPO_RUN_DIR:-${HOME}/.okupo_run}"

REPO_BACKEND_URL="${OKUPO_BACKEND_REPO:-https://github.com/IvanMatias1618/finit.git}"
REPO_FRONTEND_URL="${OKUPO_FRONTEND_REPO:-https://github.com/IvanMatias1618/okupo.git}"

# Archivos de entorno fuera de los repos Git (con fallback retrocompatible dentro de cada repo)
if [[ -n "${OKUPO_FINIT_ENV:-}" ]]; then
    FINITE_ENV="$OKUPO_FINIT_ENV"
elif [[ -f "${PROJECTS_DIR}/.finit.env" ]]; then
    FINITE_ENV="${PROJECTS_DIR}/.finit.env"
elif [[ -f "${DIR_FINITE}/.env" ]]; then
    FINITE_ENV="${DIR_FINITE}/.env"
else
    FINITE_ENV="${PROJECTS_DIR}/.finit.env"
fi
FINITE_ENV_EXAMPLE="${DIR_FINITE}/.env.example"

if [[ -n "${OKUPO_FRONT_ENV:-}" ]]; then
    FRONT_ENV="$OKUPO_FRONT_ENV"
elif [[ -f "${PROJECTS_DIR}/.okupo.env" ]]; then
    FRONT_ENV="${PROJECTS_DIR}/.okupo.env"
elif [[ -f "${DIR_FRONT}/.env" ]]; then
    FRONT_ENV="${DIR_FRONT}/.env"
else
    FRONT_ENV="${PROJECTS_DIR}/.okupo.env"
fi

# PostgreSQL local opcional (~/.postgres/data)
DIR_PG_DATA="${HOME}/.postgres/data"
PG_LOGFILE="${HOME}/.postgres/logfile"

# Archivos de logs y PIDs (en la carpeta raíz, fuera de los repos Git)
LOG_BACKEND="${OKUPO_BACKEND_LOG:-${PROJECTS_DIR}/finite.log}"
LOG_FRONTEND="${OKUPO_FRONTEND_LOG:-${PROJECTS_DIR}/frontend.log}"
PID_BACKEND="${OKUPO_BACKEND_PID:-${PROJECTS_DIR}/.finite.pid}"
PID_FRONTEND="${PIDS_DIR}/frontend.pid"
BACKEND_STATE_FILE="${PIDS_DIR}/backend.db"

# Valores por defecto (se sobreescriben al leer FINITE_ENV)
APP_ENV="development"
DATABASE_URL="postgres://postgres:postgres@localhost:5432/postgres"
DB_HOST="localhost"
DB_PORT="5432"
DB_USER="postgres"
DB_PASS=""
DB_NAME="postgres"
MAIN_DB_NAME="postgres"
JWT_SECRET=""
ADMIN_EMAIL="admin@okupo.com"
ADMIN_PASSWORD=""
ALLOWED_ORIGINS="http://localhost:5173,http://127.0.0.1:5173"
PUBLIC_APP_URL="http://localhost:5173"
PASSWORD_RESET_TTL_MINUTES=""
RESEND_API_KEY=""
RESEND_FROM=""
SUPPORT_EMAIL=""
BACKEND_PORT="${BACKEND_PORT:-3000}"
FRONTEND_PORT="${FRONTEND_PORT:-5173}"
DEV_DEFAULT_ADMIN_PASS="admin123"

# Base de datos dedicada a pruebas E2E manuales (aislada de la principal y de finite_test_db)
TEST_DB_NAME="${OKUPO_TEST_DB:-okupo_test_db}"
TEST_SANDBOX_DIR="${OKUPO_TEST_SANDBOX:-${PIDS_DIR}/test_sandbox}"

# Flags globales
FLAG_NO_COLOR=0
FLAG_NO_BUILD=0
FLAG_OFFLINE=0
FLAG_RELEASE=0
FLAG_YES=0
FLAG_SHOW_DEV_CREDS=0
FLAG_TEST_DB=0
FLAG_KEEP_FILES=0
FLAG_KEEP_ADMIN=0
LOG_LINES=50

# Estado detectado del sistema
OS_FAMILY="unknown"
OS_ID="unknown"
OS_NAME="Desconocido"
IS_WSL=0

# ==============================================================================
# 2. COLORES Y UTILIDADES DE SALIDA
# ==============================================================================
C_RESET=""
C_BOLD=""
C_DIM=""
C_CYAN=""
C_GREEN=""
C_YELLOW=""
C_RED=""
C_MAGENTA=""
C_WHITE=""
BG_GREEN=""
BG_RED=""
BG_CYAN=""

setup_colors() {
    if [[ "$FLAG_NO_COLOR" -eq 1 ]] || [[ -n "${NO_COLOR:-}" ]] || [[ ! -t 1 ]]; then
        C_RESET=""; C_BOLD=""; C_DIM=""
        C_CYAN=""; C_GREEN=""; C_YELLOW=""; C_RED=""; C_MAGENTA=""; C_WHITE=""
        BG_GREEN=""; BG_RED=""; BG_CYAN=""
        return
    fi
    C_RESET="\033[0m"
    C_BOLD="\033[1m"
    C_DIM="\033[2m"
    C_CYAN="\033[36m"
    C_GREEN="\033[32m"
    C_YELLOW="\033[33m"
    C_RED="\033[31m"
    C_MAGENTA="\033[35m"
    C_WHITE="\033[97m"
    BG_GREEN="\033[42m\033[30m"
    BG_RED="\033[41m\033[97m"
    BG_CYAN="\033[46m\033[30m"
}

info()    { printf "  %bℹ%b %s\n" "$C_CYAN" "$C_RESET" "$*"; }
ok()      { printf "  %b✔%b %s\n" "$C_GREEN" "$C_RESET" "$*"; }
warn()    { printf "  %b⚠%b %s\n" "$C_YELLOW" "$C_RESET" "$*"; }
err()     { printf "  %b✖%b %s\n" "$C_RED" "$C_RESET" "$*" >&2; }
section() { printf "\n%b%s%b\n" "${C_BOLD}${C_WHITE}" "$*" "$C_RESET"; }

banner() {
    printf "%b" "${C_CYAN}${C_BOLD}"
    cat <<'EOF'
  ██████╗ ██╗  ██╗██╗   ██╗██████╗  ██████╗       ███████╗██╗███╗   ██╗██╗████████╗
 ██╔═══██╗██║ ██╔╝██║   ██║██╔══██╗██╔═══██╗      ██╔════╝██║████╗  ██║██║╚══██╔══╝
 ██║   ██║█████═╝ ██║   ██║██████╔╝██║   ██║█████╗█████╗  ██║██╔██╗ ██║██║   ██║
 ██║   ██║██╔═██╗ ██║   ██║██╔═══╝ ██║   ██║╚════╝██╔══╝  ██║██║╚██╗██║██║   ██║
 ╚██████╔╝██║ ╚██╗╚██████╔╝██║     ╚██████╔╝      ██║     ██║██║ ╚████║██║   ██║
  ╚═════╝ ╚═╝  ╚═╝ ╚═════╝ ╚═╝      ╚═════╝       ╚═╝     ╚═╝╚═╝  ╚═══╝╚═╝   ╚═╝
EOF
    printf "       %bOkupo (React/Vite) + Finite (Rust/Axum) — Sysadmin CLI%b\n" "$C_MAGENTA" "$C_RESET"
    printf "%b  --------------------------------------------------------------------------------%b\n" "$C_DIM" "$C_RESET"
}

confirm() {
    local prompt="$1"
    if [[ "$FLAG_YES" -eq 1 ]]; then
        return 0
    fi
    if [[ ! -t 0 ]]; then
        return 1
    fi
    local ans
    read -r -p "  ${prompt} [s/N]: " ans
    [[ "$ans" =~ ^[sSyY]$ ]]
}

# ==============================================================================
# 3. DETECCIÓN DE SISTEMA OPERATIVO Y CARGA SEGURA DE .env
# ==============================================================================
detect_os() {
    if [[ -r /etc/os-release ]]; then
        # shellcheck disable=SC1091
        local id="" id_like="" pretty=""
        id="$(awk -F= '/^ID=/{gsub(/"/,"",$2); print tolower($2)}' /etc/os-release | head -n1)"
        id_like="$(awk -F= '/^ID_LIKE=/{gsub(/"/,"",$2); print tolower($2)}' /etc/os-release | head -n1)"
        pretty="$(awk '/^PRETTY_NAME=/{sub(/^PRETTY_NAME=/,""); gsub(/^"|"$/,""); print}' /etc/os-release | head -n1)"

        OS_ID="${id:-unknown}"
        OS_NAME="${pretty:-${OS_ID}}"

        case " ${id} ${id_like} " in
            *" fedora "*|*" rhel "*|*" centos "*|*" rocky "*|*" almalinux "*|*" nobara "*)
                OS_FAMILY="fedora"
                ;;
            *" debian "*|*" ubuntu "*|*" linuxmint "*|*" pop "*|*" zorin "*|*" kali "*)
                OS_FAMILY="debian"
                ;;
            *)
                OS_FAMILY="unknown"
                ;;
        esac
    fi

    if grep -qiE "microsoft|wsl" /proc/version 2>/dev/null; then
        IS_WSL=1
    fi
}

# Lee finit/.env de forma segura sin ejecutar código shell arbitrario
load_env_file() {
    [[ -f "$FINITE_ENV" ]] || return 0
    local line key val
    while IFS= read -r line || [[ -n "$line" ]]; do
        # Ignorar líneas vacías o comentarios
        [[ "$line" =~ ^[[:space:]]*$ ]] && continue
        [[ "$line" =~ ^[[:space:]]*# ]] && continue
        [[ "$line" != *=* ]] && continue

        key="${line%%=*}"
        val="${line#*=}"

        # Recortar espacios y prefijo opcional 'export '
        key="${key#export }"
        key="$(printf '%s' "$key" | tr -d '[:space:]')"
        val="${val#"${val%%[![:space:]]*}"}"
        val="${val%"${val##*[![:space:]]}"}"

        # Quitar comillas envolventes simples o dobles
        if [[ "$val" =~ ^\"(.*)\"$ ]]; then
            val="${BASH_REMATCH[1]}"
        elif [[ "$val" =~ ^\'(.*)\'$ ]]; then
            val="${BASH_REMATCH[1]}"
        fi

        case "$key" in
            APP_ENV)         APP_ENV="$val" ;;
            DATABASE_URL)    DATABASE_URL="$val" ;;
            JWT_SECRET)      JWT_SECRET="$val" ;;
            ADMIN_EMAIL)     ADMIN_EMAIL="$val" ;;
            ADMIN_PASSWORD)  ADMIN_PASSWORD="$val" ;;
            ALLOWED_ORIGINS) ALLOWED_ORIGINS="$val" ;;
            PUBLIC_APP_URL)  PUBLIC_APP_URL="$val" ;;
            PASSWORD_RESET_TTL_MINUTES) PASSWORD_RESET_TTL_MINUTES="$val" ;;
            RESEND_API_KEY)  RESEND_API_KEY="$val" ;;
            RESEND_FROM)     RESEND_FROM="$val" ;;
            SUPPORT_EMAIL)   SUPPORT_EMAIL="$val" ;;
            JWT_TTL_MINUTES) JWT_TTL_MINUTES="$val" ;;
            BIND_ADDR)       BIND_ADDR="$val" ;;
        esac
    done < "$FINITE_ENV"

    parse_database_url "$DATABASE_URL"
    MAIN_DB_NAME="$DB_NAME"
}

# Exporta variables VITE_* desde FRONT_ENV de forma segura sin ejecutar código shell
export_front_env() {
    [[ -f "$FRONT_ENV" ]] || return 0
    local line key val
    while IFS= read -r line || [[ -n "$line" ]]; do
        [[ "$line" =~ ^[[:space:]]*$ ]] && continue
        [[ "$line" =~ ^[[:space:]]*# ]] && continue
        [[ "$line" != *=* ]] && continue

        key="${line%%=*}"
        val="${line#*=}"
        key="${key#export }"
        key="$(printf '%s' "$key" | tr -d '[:space:]')"
        val="${val#"${val%%[![:space:]]*}"}"
        val="${val%"${val##*[![:space:]]}"}"

        if [[ "$val" =~ ^\"(.*)\"$ ]]; then
            val="${BASH_REMATCH[1]}"
        elif [[ "$val" =~ ^\'(.*)\'$ ]]; then
            val="${BASH_REMATCH[1]}"
        fi

        if [[ "$key" =~ ^VITE_[A-Za-z0-9_]+$ ]]; then
            export "${key}=${val}"
        fi
    done < "$FRONT_ENV"
}

parse_database_url() {
    local url="$1"
    # Soporta postgres[ql]://[user[:pass]@]host[:port]/dbname[?query]
    local stripped="${url#postgres://}"
    stripped="${stripped#postgresql://}"
    # Quitar query string
    stripped="${stripped%%\?*}"

    local authority="${stripped%%/*}"
    local path=""
    if [[ "$stripped" == */* ]]; then
        path="${stripped#*/}"
    fi
    [[ -n "$path" ]] && DB_NAME="$path"

    local userinfo="" hostport="$authority"
    if [[ "$authority" == *@* ]]; then
        userinfo="${authority%@*}"
        hostport="${authority##*@}"
        if [[ "$userinfo" == *:* ]]; then
            DB_USER="${userinfo%%:*}"
            DB_PASS="${userinfo#*:}"
        else
            DB_USER="$userinfo"
            DB_PASS=""
        fi
    fi

    if [[ "$hostport" == *:* ]]; then
        DB_HOST="${hostport%%:*}"
        DB_PORT="${hostport##*:}"
    elif [[ -n "$hostport" ]]; then
        DB_HOST="$hostport"
    fi
}

ensure_cargo_in_path() {
    if ! command -v cargo >/dev/null 2>&1 && [[ -f "${HOME}/.cargo/env" ]]; then
        # shellcheck disable=SC1091
        source "${HOME}/.cargo/env"
    fi
}

backend_bin_path() {
    if [[ "$FLAG_RELEASE" -eq 1 ]]; then
        echo "${DIR_FINITE}/target/release/Finite"
    else
        echo "${DIR_FINITE}/target/debug/Finite"
    fi
}

# ==============================================================================
# 4. HELPERS DE PROCESOS, PUERTOS Y SALUD HTTP
# ==============================================================================
get_port_pids() {
    local port="$1"
    local pids=""
    if command -v lsof >/dev/null 2>&1; then
        pids="$(lsof -tiTCP:"${port}" -sTCP:LISTEN 2>/dev/null || true)"
    fi
    if [[ -z "$pids" ]] && command -v ss >/dev/null 2>&1; then
        pids="$(ss -ltnp "sport = :${port}" 2>/dev/null \
            | sed -n 's/.*pid=\([0-9]\+\).*/\1/p' | sort -u || true)"
    fi
    printf '%s' "$pids"
}

is_pid_alive() {
    local pid="$1"
    [[ "$pid" =~ ^[0-9]+$ ]] && kill -0 "$pid" 2>/dev/null
}

pid_matches() {
    local pid="$1"
    local needle="$2"
    is_pid_alive "$pid" || return 1
    local cmdline=""
    cmdline="$(ps -p "$pid" -o args= 2>/dev/null || true)"
    [[ "$cmdline" == *"$needle"* ]]
}

read_pid_file() {
    local file="$1"
    [[ -f "$file" ]] || return 1
    local pid
    pid="$(tr -d '[:space:]' < "$file" 2>/dev/null || true)"
    [[ "$pid" =~ ^[0-9]+$ ]] || return 1
    echo "$pid"
}

graceful_stop_pid() {
    local pid="$1"
    is_pid_alive "$pid" || return 0

    kill -TERM "$pid" 2>/dev/null || true
    local i=0
    while [[ $i -lt 20 ]]; do
        if ! is_pid_alive "$pid"; then
            return 0
        fi
        sleep 0.25
        i=$((i + 1))
    done

    kill -KILL "$pid" 2>/dev/null || true
    sleep 0.2
}

graceful_stop_port() {
    local port="$1"
    local pids
    pids="$(get_port_pids "$port")"
    [[ -n "$pids" ]] || return 1

    local p
    for p in $pids; do
        graceful_stop_pid "$p"
    done
    return 0
}

get_backend_pid() {
    local pid=""
    if pid="$(read_pid_file "$PID_BACKEND")" && pid_matches "$pid" "Finite"; then
        echo "$pid"
        return 0
    fi
    pid="$(get_port_pids "$BACKEND_PORT" | head -n1 || true)"
    if [[ -n "$pid" ]]; then
        echo "$pid" > "$PID_BACKEND"
        echo "$pid"
        return 0
    fi
    return 1
}

get_frontend_pid() {
    local pid=""
    if pid="$(read_pid_file "$PID_FRONTEND")" && { pid_matches "$pid" "vite" || pid_matches "$pid" "npm"; }; then
        echo "$pid"
        return 0
    fi
    pid="$(get_port_pids "$FRONTEND_PORT" | head -n1 || true)"
    if [[ -n "$pid" ]]; then
        mkdir -p "$PIDS_DIR"
        echo "$pid" > "$PID_FRONTEND"
        echo "$pid"
        return 0
    fi
    return 1
}

check_backend_health() {
    if ! command -v curl >/dev/null 2>&1; then
        return 2
    fi
    curl -fsS --max-time 2 "http://127.0.0.1:${BACKEND_PORT}/api/health" 2>/dev/null
}

check_frontend_http() {
    if ! command -v curl >/dev/null 2>&1; then
        return 2
    fi
    curl -fsS --max-time 2 -o /dev/null "http://127.0.0.1:${FRONTEND_PORT}/" 2>/dev/null
}

# ==============================================================================
# 5. HELPERS DE POSTGRESQL Y PSQL SEGURO
# ==============================================================================
pg_is_up() {
    if command -v pg_isready >/dev/null 2>&1; then
        pg_isready -h "$DB_HOST" -p "$DB_PORT" >/dev/null 2>&1
        return $?
    fi
    [[ -n "$(get_port_pids "$DB_PORT")" ]]
}

# Ejecuta psql pasando credenciales por variables de entorno (no en argv)
run_psql() {
    run_psql_db "$DB_NAME" "$@"
}

run_psql_db() {
    local target_db="$1"
    shift
    command -v psql >/dev/null 2>&1 || return 127
    PGHOST="$DB_HOST" \
    PGPORT="$DB_PORT" \
    PGUSER="$DB_USER" \
    PGPASSWORD="$DB_PASS" \
    PGDATABASE="$target_db" \
    PGCONNECT_TIMEOUT=3 \
        psql -v ON_ERROR_STOP=1 "$@"
}

validate_db_name() {
    local name="$1"
    [[ "$name" =~ ^[a-zA-Z_][a-zA-Z0-9_]*$ ]]
}

assert_safe_test_db() {
    local name="$1"
    if ! validate_db_name "$name"; then
        err "Nombre de base de datos inválido: '${name}' (usa solo letras, números y guion bajo)."
        return 1
    fi
    case "$name" in
        postgres|template0|template1|"$MAIN_DB_NAME")
            err "Operación bloqueada por seguridad: '${name}' está protegida (es DB del sistema o la principal de .env)."
            return 1
            ;;
    esac
    return 0
}

build_db_url_for() {
    local target_db="$1"
    local scheme="postgres://"
    local rest=""
    if [[ "$DATABASE_URL" == postgresql://* ]]; then
        scheme="postgresql://"
        rest="${DATABASE_URL#postgresql://}"
    else
        rest="${DATABASE_URL#postgres://}"
    fi
    local query=""
    if [[ "$rest" == *\?* ]]; then
        query="?${rest#*\?}"
        rest="${rest%%\?*}"
    fi
    local authority="${rest%%/*}"
    printf '%s%s/%s%s' "$scheme" "$authority" "$target_db" "$query"
}

db_exists() {
    local name="$1"
    validate_db_name "$name" || return 1
    local out=""
    out="$(run_psql_db "postgres" -tAc "SELECT 1 FROM pg_database WHERE datname = '${name}';" 2>/dev/null || true)"
    [[ "$out" == "1" ]]
}

ensure_test_db_exists() {
    assert_safe_test_db "$TEST_DB_NAME" || return 1
    if db_exists "$TEST_DB_NAME"; then
        ok "Base de pruebas existente: ${TEST_DB_NAME}"
        return 0
    fi
    info "Creando base de datos dedicada a pruebas: ${TEST_DB_NAME}..."
    if ! run_psql_db "postgres" -c "CREATE DATABASE \"${TEST_DB_NAME}\";" >/dev/null; then
        err "No se pudo crear '${TEST_DB_NAME}'. Verifica permisos/autenticación con: $(basename "$0") doctor"
        return 1
    fi
    ok "Base de pruebas creada: ${TEST_DB_NAME}"
}

clean_sandbox_docs() {
    local docs_dir="${TEST_SANDBOX_DIR}/DOCS"
    if [[ "$FLAG_KEEP_FILES" -eq 1 ]]; then
        info "Se conservaron los archivos de prueba (--keep-files): ${docs_dir}"
        return 0
    fi
    if [[ -d "$docs_dir" ]]; then
        # Doble guarda para jamás borrar fuera del sandbox
        case "$docs_dir" in
            "${TEST_SANDBOX_DIR}/DOCS")
                rm -rf "$docs_dir"
                ok "Archivos subidos en sandbox eliminados (${docs_dir})."
                ;;
        esac
    fi
}

active_backend_db() {
    if get_backend_pid >/dev/null 2>&1 && [[ -f "$BACKEND_STATE_FILE" ]]; then
        tr -d '[:space:]' < "$BACKEND_STATE_FILE" 2>/dev/null || true
    fi
}

activate_test_db_mode() {
    assert_safe_test_db "$TEST_DB_NAME" || return 1
    FLAG_TEST_DB=1
    DB_NAME="$TEST_DB_NAME"
    DATABASE_URL="$(build_db_url_for "$TEST_DB_NAME")"
}

pg_hba_path() {
    local p
    for p in /var/lib/pgsql/data/pg_hba.conf /etc/postgresql/*/main/pg_hba.conf; do
        if [[ -r "$p" ]]; then
            echo "$p"
            return 0
        fi
    done
    # En Fedora suele requerir sudo para leer /var/lib/pgsql/data
    if [[ "$OS_FAMILY" == "fedora" ]] && command -v sudo >/dev/null 2>&1; then
        if sudo -n test -f /var/lib/pgsql/data/pg_hba.conf 2>/dev/null; then
            echo "/var/lib/pgsql/data/pg_hba.conf"
            return 0
        fi
    fi
    return 1
}

fedora_pg_hba_has_ident() {
    local sudo_cmd=(sudo)
    if [[ "${1:-}" == "--non-interactive" ]]; then
        sudo_cmd=(sudo -n)
    fi
    [[ "$OS_FAMILY" == "fedora" ]] || return 1
    local hba="/var/lib/pgsql/data/pg_hba.conf"
    "${sudo_cmd[@]}" test -f "$hba" 2>/dev/null || return 1
    "${sudo_cmd[@]}" grep -Eq '^host[[:space:]]+all[[:space:]]+all[[:space:]]+(127\.0\.0\.1/32|::1/128)[[:space:]]+ident([[:space:]]|$)' "$hba" 2>/dev/null
}

start_postgres() {
    section "🐘 PostgreSQL (${DB_HOST}:${DB_PORT})"
    if pg_is_up; then
        ok "PostgreSQL ya está activo."
        return 0
    fi

    if [[ -d "$DIR_PG_DATA" ]] && command -v pg_ctl >/dev/null 2>&1; then
        info "Iniciando clúster local (~/.postgres/data)..."
        pg_ctl -D "$DIR_PG_DATA" -l "$PG_LOGFILE" start >/dev/null 2>&1 || true
    elif command -v systemctl >/dev/null 2>&1 && [[ -d /run/systemd/system ]]; then
        info "Iniciando servicio del sistema con systemctl..."
        if [[ "$OS_FAMILY" == "fedora" ]] && ! sudo test -f /var/lib/pgsql/data/PG_VERSION 2>/dev/null; then
            warn "PostgreSQL aún no está inicializado en Fedora."
            if command -v postgresql-setup >/dev/null 2>&1; then
                info "Ejecutando: sudo postgresql-setup --initdb"
                sudo postgresql-setup --initdb
            else
                err "No se encontró 'postgresql-setup'. Ejecuta: sudo dnf install -y postgresql-server"
                return 1
            fi
        fi
        sudo systemctl start postgresql
    elif command -v service >/dev/null 2>&1; then
        info "Iniciando servicio PostgreSQL con service..."
        sudo service postgresql start
    else
        err "No se encontró ~/.postgres/data, systemctl ni service para iniciar PostgreSQL."
        return 1
    fi

    local i=0
    while [[ $i -lt 15 ]]; do
        if pg_is_up; then
            ok "PostgreSQL iniciado correctamente."
            return 0
        fi
        sleep 0.5
        i=$((i + 1))
    done

    err "PostgreSQL no respondió en ${DB_HOST}:${DB_PORT}."
    if [[ -d "$DIR_PG_DATA" ]]; then
        info "Revisa el log: ${PG_LOGFILE}"
    else
        info "Revisa el estado: sudo systemctl status postgresql"
    fi
    return 1
}

stop_postgres() {
    section "🐘 Deteniendo PostgreSQL"
    if ! pg_is_up; then
        info "PostgreSQL ya estaba apagado."
        return 0
    fi

    if [[ -d "$DIR_PG_DATA" ]] && command -v pg_ctl >/dev/null 2>&1; then
        pg_ctl -D "$DIR_PG_DATA" stop -m fast >/dev/null 2>&1 || true
    elif command -v systemctl >/dev/null 2>&1 && [[ -d /run/systemd/system ]]; then
        sudo systemctl stop postgresql
    elif command -v service >/dev/null 2>&1; then
        sudo service postgresql stop
    fi

    sleep 0.8
    if pg_is_up; then
        warn "PostgreSQL sigue respondiendo en ${DB_HOST}:${DB_PORT}."
        return 1
    fi
    ok "PostgreSQL apagado."
}

# ==============================================================================
# 6. COMPILACIÓN Y CONTROL DE SERVICIOS
# ==============================================================================
build_backend() {
    ensure_cargo_in_path
    if [[ ! -d "$DIR_FINITE" ]]; then
        err "No se encontró el directorio backend: ${DIR_FINITE}"
        return 1
    fi
    if ! command -v cargo >/dev/null 2>&1; then
        err "Cargo no está instalado o no está en PATH. Ejecuta: $0 install"
        return 1
    fi

    local args=("build")
    local profile="debug"
    local extra=""
    if [[ "$FLAG_RELEASE" -eq 1 ]]; then
        args+=("--release")
        profile="release"
    fi
    if [[ "$FLAG_OFFLINE" -eq 1 ]]; then
        args+=("--offline")
        extra=", --offline"
    fi

    info "Compilando Finite (${profile}${extra})..."
    local build_log
    build_log="$(mktemp)"
    if ! (cd "$DIR_FINITE" && cargo "${args[@]}" >"$build_log" 2>&1); then
        err "Falló la compilación de Finite. Últimas líneas del error:"
        tail -n 30 "$build_log" >&2
        rm -f "$build_log"
        return 1
    fi
    rm -f "$build_log"

    local bin
    bin="$(backend_bin_path)"
    if [[ ! -x "$bin" ]]; then
        err "La compilación terminó pero no existe el binario esperado: ${bin}"
        return 1
    fi
    ok "Binario listo: ${bin}"
}

start_backend() {
    if ! start_postgres; then
        err "Abortando inicio de Finite porque PostgreSQL no está disponible."
        return 1
    fi

    section "⚙️  Backend Finite (Puerto ${BACKEND_PORT})"
    if [[ ! -d "$DIR_FINITE" ]]; then
        err "No se encontró el directorio ${DIR_FINITE}."
        return 1
    fi

    local existing_pid=""
    if existing_pid="$(get_backend_pid)"; then
        local running_db
        running_db="$(active_backend_db)"
        if [[ -n "$running_db" && "$running_db" != "$DB_NAME" ]]; then
            warn "Finite ya está corriendo (PID: ${existing_pid}) usando otra DB: '${running_db}' (pediste '${DB_NAME}')."
            info "Para cambiar de DB ejecuta: $(basename "$0") restart backend$( [[ $FLAG_TEST_DB -eq 1 ]] && echo ' --test-db' || echo '' )"
            return 1
        fi
        warn "Finite ya está corriendo (PID: ${existing_pid}) en http://localhost:${BACKEND_PORT}$( [[ -n "$running_db" ]] && echo " [DB: ${running_db}]" || echo '' )"
        return 0
    fi

    if [[ "$FLAG_TEST_DB" -eq 1 ]]; then
        ensure_test_db_exists || return 1
        mkdir -p "$TEST_SANDBOX_DIR"
        warn "MODO PRUEBAS ACTIVO → DB: ${DB_NAME} | uploads aislados en: ${TEST_SANDBOX_DIR}/DOCS"
    fi

    local bin
    bin="$(backend_bin_path)"
    if [[ "$FLAG_NO_BUILD" -eq 1 ]]; then
        if [[ ! -x "$bin" ]]; then
            err "Se indicó --no-build pero no existe ${bin}."
            return 1
        fi
        info "Omitiendo compilación (--no-build); usando ${bin}"
    else
        build_backend || return 1
    fi

    local run_cwd="$DIR_FINITE"
    if [[ "$FLAG_TEST_DB" -eq 1 ]]; then
        run_cwd="$TEST_SANDBOX_DIR"
    fi

    mkdir -p "$PIDS_DIR"
    info "Lanzando Finite en segundo plano (DB: ${DB_NAME})..."
    (
        cd "$run_cwd" || exit 1
        export DATABASE_URL="$DATABASE_URL"
        export APP_ENV="$APP_ENV"
        export ADMIN_EMAIL="$ADMIN_EMAIL"
        export ALLOWED_ORIGINS="$ALLOWED_ORIGINS"
        export PUBLIC_APP_URL="$PUBLIC_APP_URL"
        [[ -n "$JWT_SECRET" ]] && export JWT_SECRET="$JWT_SECRET"
        [[ -n "$ADMIN_PASSWORD" ]] && export ADMIN_PASSWORD="$ADMIN_PASSWORD"
        [[ -n "$PASSWORD_RESET_TTL_MINUTES" ]] && export PASSWORD_RESET_TTL_MINUTES="$PASSWORD_RESET_TTL_MINUTES"
        [[ -n "$RESEND_API_KEY" ]] && export RESEND_API_KEY="$RESEND_API_KEY"
        [[ -n "$RESEND_FROM" ]] && export RESEND_FROM="$RESEND_FROM"
        [[ -n "$SUPPORT_EMAIL" ]] && export SUPPORT_EMAIL="$SUPPORT_EMAIL"
        [[ -n "${JWT_TTL_MINUTES:-}" ]] && export JWT_TTL_MINUTES="$JWT_TTL_MINUTES"
        [[ -n "${BIND_ADDR:-}" ]] && export BIND_ADDR="$BIND_ADDR"
        if command -v setsid >/dev/null 2>&1; then
            nohup setsid "$bin" >"$LOG_BACKEND" 2>&1 </dev/null & echo $! >"$PID_BACKEND"
        else
            nohup "$bin" >"$LOG_BACKEND" 2>&1 </dev/null & echo $! >"$PID_BACKEND"
        fi
    )

    local new_pid
    new_pid="$(read_pid_file "$PID_BACKEND" || true)"

    printf "  %b⏳ Esperando /api/health en :%s%b" "$C_DIM" "$BACKEND_PORT" "$C_RESET"
    local i=0 health_json="" started=0
    while [[ $i -lt 25 ]]; do
        if [[ -n "$new_pid" ]] && ! is_pid_alive "$new_pid"; then
            break
        fi
        if health_json="$(check_backend_health)"; then
            started=1
            break
        fi
        if [[ -n "$(get_port_pids "$BACKEND_PORT")" ]] && ! command -v curl >/dev/null 2>&1; then
            started=1
            break
        fi
        printf "."
        sleep 0.5
        i=$((i + 1))
    done
    printf "\n"

    if [[ "$started" -eq 1 ]]; then
        echo "$DB_NAME" > "$BACKEND_STATE_FILE"
        ok "Finite encendido en http://localhost:${BACKEND_PORT} (PID: ${new_pid:-?} | DB: ${DB_NAME})"
        [[ -n "$health_json" ]] && info "Health: ${health_json}"
        info "Log: ${LOG_BACKEND}"
        return 0
    fi

    err "Finite no superó la verificación de salud en :${BACKEND_PORT}."
    if [[ -f "$LOG_BACKEND" ]]; then
        printf "\n  %bÚltimas líneas de %s:%b\n" "$C_YELLOW" "$LOG_BACKEND" "$C_RESET"
        tail -n 20 "$LOG_BACKEND"
    fi
    rm -f "$PID_BACKEND" "$BACKEND_STATE_FILE"
    return 1
}

start_frontend() {
    section "🖥️  Frontend Okupo (Puerto ${FRONTEND_PORT})"
    if [[ ! -d "$DIR_FRONT" ]]; then
        err "No se encontró el directorio ${DIR_FRONT}."
        return 1
    fi
    if ! command -v npm >/dev/null 2>&1; then
        err "npm no está instalado. Ejecuta: $0 install"
        return 1
    fi
    if [[ ! -d "${DIR_FRONT}/node_modules" ]]; then
        warn "No existe node_modules; instalando dependencias con npm install..."
        (cd "$DIR_FRONT" && npm install)
    fi

    local existing_pid=""
    if existing_pid="$(get_frontend_pid)"; then
        warn "Frontend ya está corriendo (PID: ${existing_pid}) en http://localhost:${FRONTEND_PORT}"
        return 0
    fi

    mkdir -p "$PIDS_DIR"
    info "Lanzando Vite dev server en segundo plano..."
    (
        cd "$DIR_FRONT" || exit 1
        export_front_env
        if command -v setsid >/dev/null 2>&1; then
            nohup setsid npm run dev -- --host 0.0.0.0 --port "$FRONTEND_PORT" >"$LOG_FRONTEND" 2>&1 </dev/null & echo $! >"$PID_FRONTEND"
        else
            nohup npm run dev -- --host 0.0.0.0 --port "$FRONTEND_PORT" >"$LOG_FRONTEND" 2>&1 </dev/null & echo $! >"$PID_FRONTEND"
        fi
    )

    local new_pid
    new_pid="$(read_pid_file "$PID_FRONTEND" || true)"

    printf "  %b⏳ Esperando servidor Vite en :%s%b" "$C_DIM" "$FRONTEND_PORT" "$C_RESET"
    local i=0 started=0
    while [[ $i -lt 20 ]]; do
        if [[ -n "$new_pid" ]] && ! is_pid_alive "$new_pid"; then
            break
        fi
        if check_frontend_http || [[ -n "$(get_port_pids "$FRONTEND_PORT")" ]]; then
            started=1
            break
        fi
        printf "."
        sleep 0.5
        i=$((i + 1))
    done
    printf "\n"

    if [[ "$started" -eq 1 ]]; then
        ok "Frontend encendido en http://localhost:${FRONTEND_PORT} (PID: ${new_pid:-?})"
        info "Log: ${LOG_FRONTEND}"
        return 0
    fi

    err "Frontend no respondió en :${FRONTEND_PORT}."
    if [[ -f "$LOG_FRONTEND" ]]; then
        printf "\n  %bÚltimas líneas de %s:%b\n" "$C_YELLOW" "$LOG_FRONTEND" "$C_RESET"
        tail -n 20 "$LOG_FRONTEND"
    fi
    rm -f "$PID_FRONTEND"
    return 1
}

stop_backend() {
    section "🛑 Deteniendo Backend Finite"
    local stopped=0
    local pid=""
    if pid="$(read_pid_file "$PID_BACKEND")"; then
        if pid_matches "$pid" "Finite"; then
            info "Enviando SIGTERM a Finite (PID: ${pid})..."
            graceful_stop_pid "$pid"
            stopped=1
        fi
        rm -f "$PID_BACKEND"
    fi

    if graceful_stop_port "$BACKEND_PORT"; then
        info "Puerto :${BACKEND_PORT} liberado."
        stopped=1
    fi

    if [[ "$stopped" -eq 1 ]]; then
        rm -f "$BACKEND_STATE_FILE"
        ok "Finite detenido."
    else
        rm -f "$BACKEND_STATE_FILE"
        info "Finite no estaba en ejecución."
    fi
}

stop_frontend() {
    section "🛑 Deteniendo Frontend Okupo"
    local stopped=0
    local pid=""
    if pid="$(read_pid_file "$PID_FRONTEND")"; then
        if pid_matches "$pid" "vite" || pid_matches "$pid" "npm"; then
            info "Enviando SIGTERM al grupo de Vite (PID: ${pid})..."
            # Si fue lanzado con setsid, detener el grupo evita dejar node/vite huérfano
            if is_pid_alive "$pid"; then
                kill -TERM -- "-${pid}" 2>/dev/null || graceful_stop_pid "$pid"
                sleep 0.5
                if is_pid_alive "$pid"; then
                    kill -KILL -- "-${pid}" 2>/dev/null || true
                fi
            fi
            stopped=1
        fi
        rm -f "$PID_FRONTEND"
    fi

    if graceful_stop_port "$FRONTEND_PORT"; then
        info "Puerto :${FRONTEND_PORT} liberado."
        stopped=1
    fi

    if [[ "$stopped" -eq 1 ]]; then
        ok "Frontend detenido."
    else
        info "Frontend no estaba en ejecución."
    fi
}

cmd_start() {
    local target="${1:-all}"
    banner
    case "$target" in
        all|todo)
            start_backend
            start_frontend
            printf "\n%b--------------------------------------------------------------------------------%b\n" "$C_DIM" "$C_RESET"
            printf "  %bFrontend:%b %bhttp://localhost:%s%b\n" "$C_BOLD" "$C_RESET" "$C_CYAN" "$FRONTEND_PORT" "$C_RESET"
            printf "  %bBackend:%b  %bhttp://localhost:%s/api/health%b\n" "$C_BOLD" "$C_RESET" "$C_CYAN" "$BACKEND_PORT" "$C_RESET"
            printf "  %bAdmins:%b   %b%s admins%b\n" "$C_BOLD" "$C_RESET" "$C_DIM" "$(basename "$0")" "$C_RESET"
            printf "  %bApagar:%b   %b%s stop%b\n\n" "$C_BOLD" "$C_RESET" "$C_DIM" "$(basename "$0")" "$C_RESET"
            ;;
        backend|finit|finite|api)
            start_backend
            ;;
        frontend|front|okupo|web|vite)
            start_frontend
            ;;
        db|pg|postgres|postgresql)
            start_postgres
            ;;
        *)
            err "Objetivo desconocido para 'start': ${target} (usa: all|backend|frontend|db)"
            return 1
            ;;
    esac
}

cmd_stop() {
    local target="${1:-all}"
    banner
    case "$target" in
        all|todo)
            stop_backend
            stop_frontend
            ;;
        backend|finit|finite|api)
            stop_backend
            ;;
        frontend|front|okupo|web|vite)
            stop_frontend
            ;;
        db|pg|postgres|postgresql)
            stop_postgres
            ;;
        *)
            err "Objetivo desconocido para 'stop': ${target} (usa: all|backend|frontend|db)"
            return 1
            ;;
    esac
}

cmd_stop_all() {
    banner
    stop_backend
    stop_frontend
    stop_postgres
    printf "\n%b  🛑 TODOS LOS SERVICIOS DETENIDOS  %b\n\n" "$BG_RED" "$C_RESET"
}

cmd_restart() {
    local target="${1:-all}"
    cmd_stop "$target"
    sleep 0.5
    cmd_start "$target"
}

# ==============================================================================
# 7. ESTADO, LOGS, DIAGNÓSTICO (DOCTOR) Y CUENTAS ADMIN
# ==============================================================================
cmd_status() {
    banner
    section "📊 ESTADO DEL ENTORNO OKUPO-FINIT"
    printf "  Sistema:       %s%s (%s)\n" "$OS_NAME" "$( [[ $IS_WSL -eq 1 ]] && echo ' [WSL]' || echo '' )" "$OS_FAMILY"
    printf "  Entorno app:   %s\n" "$APP_ENV"

    printf "\n  🐘 PostgreSQL (%s:%s):  " "$DB_HOST" "$DB_PORT"
    if pg_is_up; then
        printf "%b[ACTIVO]%b\n" "${C_GREEN}${C_BOLD}" "$C_RESET"
    else
        printf "%b[APAGADO]%b\n" "${C_RED}${C_BOLD}" "$C_RESET"
    fi

    printf "  ⚙️  Finite Backend (:%s):  " "$BACKEND_PORT"
    local bpid="" health="" active_db=""
    active_db="$(active_backend_db)"
    if bpid="$(get_backend_pid)"; then
        local db_badge=""
        if [[ -n "$active_db" ]]; then
            if [[ "$active_db" == "$TEST_DB_NAME" ]]; then
                db_badge=" | ${C_YELLOW}${C_BOLD}MODO PRUEBAS: ${active_db}${C_RESET}"
            else
                db_badge=" | DB: ${active_db}"
            fi
        fi
        if health="$(check_backend_health)"; then
            printf "%b[ACTIVO]%b (PID: %s | health: %s%b)\n" "${C_GREEN}${C_BOLD}" "$C_RESET" "$bpid" "$health" "$db_badge"
        else
            printf "%b[PUERTO ABIERTO]%b (PID: %s | /api/health no responde%b)\n" "${C_YELLOW}${C_BOLD}" "$C_RESET" "$bpid" "$db_badge"
        fi
    else
        printf "%b[APAGADO]%b\n" "${C_RED}${C_BOLD}" "$C_RESET"
    fi

    printf "  🖥️  Frontend Okupo (:%s):  " "$FRONTEND_PORT"
    local fpid=""
    if fpid="$(get_frontend_pid)"; then
        printf "%b[ACTIVO]%b (PID: %s | http://localhost:%s)\n" "${C_GREEN}${C_BOLD}" "$C_RESET" "$fpid" "$FRONTEND_PORT"
    else
        printf "%b[APAGADO]%b\n" "${C_RED}${C_BOLD}" "$C_RESET"
    fi

    printf "\n%b--------------------------------------------------------------------------------%b\n" "$C_DIM" "$C_RESET"
    printf "  Backend dir:   %s\n" "$DIR_FINITE"
    printf "  Frontend dir:  %s\n" "$DIR_FRONT"
    printf "  Env backend:   %s\n" "$FINITE_ENV"
    printf "  Env frontend:  %s\n" "$FRONT_ENV"
    printf "  Log backend:   %s\n" "$LOG_BACKEND"
    printf "  Log frontend:  %s\n" "$LOG_FRONTEND"
    printf "%b--------------------------------------------------------------------------------%b\n\n" "$C_DIM" "$C_RESET"
}

cmd_logs() {
    local target="${1:-backend}"
    banner
    case "$target" in
        backend|finit|finite|api)
            section "📄 LOGS BACKEND (últimas ${LOG_LINES} líneas + seguimiento, Ctrl+C para salir)"
            [[ -f "$LOG_BACKEND" ]] || { warn "Aún no existe ${LOG_BACKEND}"; return 1; }
            tail -n "$LOG_LINES" -f "$LOG_BACKEND"
            ;;
        frontend|front|okupo|web|vite)
            section "📄 LOGS FRONTEND (últimas ${LOG_LINES} líneas + seguimiento, Ctrl+C para salir)"
            [[ -f "$LOG_FRONTEND" ]] || { warn "Aún no existe ${LOG_FRONTEND}"; return 1; }
            tail -n "$LOG_LINES" -f "$LOG_FRONTEND"
            ;;
        all|todo)
            section "📄 LOGS COMBINADOS (backend + frontend, Ctrl+C para salir)"
            local files=()
            [[ -f "$LOG_BACKEND" ]] && files+=("$LOG_BACKEND")
            [[ -f "$LOG_FRONTEND" ]] && files+=("$LOG_FRONTEND")
            [[ ${#files[@]} -gt 0 ]] || { warn "Aún no hay archivos de log generados."; return 1; }
            tail -n "$LOG_LINES" -f "${files[@]}"
            ;;
        *)
            err "Objetivo desconocido para 'logs': ${target} (usa: backend|frontend|all)"
            return 1
            ;;
    esac
}

cmd_admins() {
    banner
    section "👑 CUENTAS ADMINISTRADORAS DE OKUPO (ADMINOKUPO)"

    printf "\n  %bConfiguración de bootstrap (.env / defaults):%b\n" "$C_BOLD" "$C_RESET"
    printf "    • ADMIN_EMAIL:     %b%s%b\n" "$C_CYAN" "$ADMIN_EMAIL" "$C_RESET"
    printf "    • APP_ENV:         %s\n" "$APP_ENV"

    if [[ -n "$ADMIN_PASSWORD" ]]; then
        printf "    • ADMIN_PASSWORD:  %bconfigurada en finit/.env%b (oculta por seguridad)\n" "$C_GREEN" "$C_RESET"
    elif [[ "$APP_ENV" == "production" ]]; then
        printf "    • ADMIN_PASSWORD:  %bNO DEFINIDA (obligatoria en production)%b\n" "$C_RED" "$C_RESET"
    else
        if [[ "$FLAG_SHOW_DEV_CREDS" -eq 1 ]]; then
            printf "    • ADMIN_PASSWORD:  %b%s%b %b(fallback solo desarrollo)%b\n" "$C_YELLOW" "$DEV_DEFAULT_ADMIN_PASS" "$C_RESET" "$C_DIM" "$C_RESET"
        else
            printf "    • ADMIN_PASSWORD:  %busando fallback de desarrollo%b (usa --show-dev-creds para mostrar)\n" "$C_YELLOW" "$C_RESET"
        fi
    fi

    printf "    • URL panel admin: %b%s/admin%b\n" "$C_CYAN" "${PUBLIC_APP_URL%/}" "$C_RESET"

    section "🗄️  Cuentas con rol 'Admin' en PostgreSQL (${DB_HOST}:${DB_PORT}/${DB_NAME})"
    if ! command -v psql >/dev/null 2>&1; then
        err "psql no está instalado. No se puede consultar la base de datos."
        return 1
    fi
    if ! pg_is_up; then
        warn "PostgreSQL no está activo. Enciéndelo con: $(basename "$0") start db"
        return 1
    fi

    local sql_admins="SELECT name AS \"Nombre\", email AS \"Correo\", rol AS \"Rol\", to_char(created_at AT TIME ZONE 'UTC', 'YYYY-MM-DD HH24:MI') AS \"Creado (UTC)\" FROM users WHERE rol = 'Admin' ORDER BY created_at ASC;"
    local output=""
    if ! output="$(run_psql -P border=2 -c "$sql_admins" 2>&1)"; then
        err "No se pudo consultar PostgreSQL:"
        printf "    %s\n" "$output" >&2
        if [[ "$OS_FAMILY" == "fedora" ]]; then
            warn "En Fedora, si ves error 'Ident authentication failed', ejecuta: $(basename "$0") doctor"
        fi
        return 1
    fi

    printf "%s\n" "$output"

    section "📈 Resumen de usuarios por rol"
    run_psql -P border=2 -c "SELECT rol AS \"Rol\", COUNT(*) AS \"Total\" FROM users GROUP BY rol ORDER BY rol;" 2>/dev/null || true

    printf "\n  %bNota de seguridad:%b las contraseñas en PostgreSQL se almacenan con bcrypt y nunca se imprimen.\n" "$C_DIM" "$C_RESET"
    printf "  Los administradores adicionales solo se crean desde el bootstrap inicial o herramientas de administración.\n\n"
}

# ==============================================================================
# 7B. BASE DE DATOS DEDICADA A PRUEBAS MANUALES (E2E SANDBOX)
# ==============================================================================
test_db_status() {
    banner
    section "🧪 BASE DE DATOS DE PRUEBAS MANUALES (SANDBOX)"
    printf "  DB de pruebas:   %b%s%b (principal protegida: %s)\n" "$C_CYAN" "$TEST_DB_NAME" "$C_RESET" "$MAIN_DB_NAME"
    printf "  Uploads sandbox: %s/DOCS\n" "$TEST_SANDBOX_DIR"

    local active_db=""
    active_db="$(active_backend_db)"
    if [[ "$active_db" == "$TEST_DB_NAME" ]]; then
        printf "  Backend actual:  %b[CONECTADO A %s]%b\n" "${C_GREEN}${C_BOLD}" "$TEST_DB_NAME" "$C_RESET"
    elif [[ -n "$active_db" ]]; then
        printf "  Backend actual:  %b[CONECTADO A %s]%b (usa '%s test-db start' para cambiar)\n" "$C_YELLOW" "$active_db" "$C_RESET" "$(basename "$0")"
    else
        printf "  Backend actual:  %b[APAGADO]%b\n" "$C_DIM" "$C_RESET"
    fi

    if [[ -d "${TEST_SANDBOX_DIR}/DOCS" ]]; then
        local file_count dir_size
        file_count="$(find "${TEST_SANDBOX_DIR}/DOCS" -type f 2>/dev/null | wc -l | tr -d '[:space:]')"
        dir_size="$(du -sh "${TEST_SANDBOX_DIR}/DOCS" 2>/dev/null | awk '{print $1}')"
        printf "  Archivos DOCS:   %s archivo(s) (%s)\n" "${file_count:-0}" "${dir_size:-0}"
    else
        printf "  Archivos DOCS:   0 archivo(s)\n"
    fi

    if ! pg_is_up; then
        printf "\n"
        warn "PostgreSQL está apagado. Enciéndelo con: $(basename "$0") test-db start"
        return 0
    fi

    if ! db_exists "$TEST_DB_NAME"; then
        printf "\n"
        info "La base '${TEST_DB_NAME}' aún no existe. Créala e inicia el stack con: $(basename "$0") test-db start"
        return 0
    fi

    printf "\n"
    ok "Base '${TEST_DB_NAME}' existe en ${DB_HOST}:${DB_PORT}."
    local union_sql
    union_sql="$(run_psql_db "$TEST_DB_NAME" -tAc "
        SELECT 'SELECT ''' || tablename || ''' AS \"Tabla\", COUNT(*) AS \"Filas\" FROM public.' || quote_ident(tablename)
        FROM pg_tables
        WHERE schemaname = 'public' AND tablename <> '_sqlx_migrations'
        ORDER BY tablename;" 2>/dev/null | awk '{if (NR>1) print "UNION ALL"; print}' || true)"
    if [[ -n "$union_sql" ]]; then
        section "📋 Conteo de filas en '${TEST_DB_NAME}'"
        run_psql_db "$TEST_DB_NAME" -P border=2 -c "${union_sql};" 2>/dev/null || true
    else
        info "La base '${TEST_DB_NAME}' está vacía (sin migraciones aplicadas aún)."
    fi
    printf "\n"
}

terminate_db_connections() {
    local name="$1"
    run_psql_db "postgres" -c \
        "SELECT pg_terminate_backend(pid) FROM pg_stat_activity WHERE datname = '${name}' AND pid <> pg_backend_pid();" \
        >/dev/null 2>&1 || true
}

test_db_start() {
    assert_safe_test_db "$TEST_DB_NAME" || return 1
    banner
    printf "%b  🧪 INICIANDO ENTORNO E2E EN BASE DEDICADA (%s)  %b\n" "$BG_CYAN" "$TEST_DB_NAME" "$C_RESET"

    start_postgres || return 1
    activate_test_db_mode || return 1
    ensure_test_db_exists || return 1

    local running_db=""
    running_db="$(active_backend_db)"
    if [[ -n "$running_db" && "$running_db" != "$TEST_DB_NAME" ]]; then
        warn "Deteniendo backend que usaba '${running_db}' para cambiar a '${TEST_DB_NAME}'..."
        stop_backend
    fi

    start_backend || return 1
    start_frontend || return 1

    printf "\n%b--------------------------------------------------------------------------------%b\n" "$C_DIM" "$C_RESET"
    printf "  %bMODO PRUEBAS:%b %b%s%b (tu DB principal '%s' y finit/DOCS están intactos)\n" "$C_BOLD" "$C_RESET" "$C_YELLOW" "$TEST_DB_NAME" "$C_RESET" "$MAIN_DB_NAME"
    printf "  %bFrontend:%b     http://localhost:%s\n" "$C_BOLD" "$C_RESET" "$FRONTEND_PORT"
    printf "  %bBackend:%b      http://localhost:%s/api/health\n" "$C_BOLD" "$C_RESET" "$BACKEND_PORT"
    printf "  %bLimpiar:%b      %s test-db clean\n" "$C_BOLD" "$C_RESET" "$(basename "$0")"
    printf "  %bRecrear:%b      %s test-db reset\n" "$C_BOLD" "$C_RESET" "$(basename "$0")"
    printf "  %bVolver DB:%b    %s test-db use-main\n\n" "$C_BOLD" "$C_RESET" "$(basename "$0")"
}

test_db_clean() {
    assert_safe_test_db "$TEST_DB_NAME" || return 1
    banner
    section "🧹 LIMPIANDO DATOS DE '${TEST_DB_NAME}'"

    if ! pg_is_up; then
        err "PostgreSQL no está activo. Enciéndelo con: $(basename "$0") start db"
        return 1
    fi
    if ! db_exists "$TEST_DB_NAME"; then
        info "La base '${TEST_DB_NAME}' no existe todavía. Nada que limpiar."
        clean_sandbox_docs
        return 0
    fi

    if ! confirm "¿Vaciar tablas de '${TEST_DB_NAME}'$( [[ $FLAG_KEEP_ADMIN -eq 1 ]] && echo ' (conservando Admins)' || echo '' )$( [[ $FLAG_KEEP_FILES -eq 0 ]] && echo ' y borrar DOCS del sandbox' || echo '' )?"; then
        info "Cancelado."
        return 0
    fi

    if [[ "$FLAG_KEEP_ADMIN" -eq 1 ]]; then
        local other_tables
        other_tables="$(run_psql_db "$TEST_DB_NAME" -tAc "
            SELECT string_agg('public.' || quote_ident(tablename), ', ')
            FROM pg_tables
            WHERE schemaname = 'public' AND tablename NOT IN ('_sqlx_migrations', 'users');" 2>/dev/null || true)"
        if [[ -n "$other_tables" ]]; then
            run_psql_db "$TEST_DB_NAME" -c "TRUNCATE TABLE ${other_tables} RESTART IDENTITY CASCADE;" >/dev/null
        fi
        run_psql_db "$TEST_DB_NAME" -c "DELETE FROM public.users WHERE rol <> 'Admin';" >/dev/null 2>&1 || true
        ok "Datos de prueba borrados (esquema y cuentas Admin conservadas)."
    else
        local all_tables
        all_tables="$(run_psql_db "$TEST_DB_NAME" -tAc "
            SELECT string_agg('public.' || quote_ident(tablename), ', ')
            FROM pg_tables
            WHERE schemaname = 'public' AND tablename <> '_sqlx_migrations';" 2>/dev/null || true)"
        if [[ -n "$all_tables" ]]; then
            run_psql_db "$TEST_DB_NAME" -c "TRUNCATE TABLE ${all_tables} RESTART IDENTITY CASCADE;" >/dev/null
            ok "Todas las tablas de '${TEST_DB_NAME}' fueron vaciadas (migraciones conservadas)."
        else
            info "La base '${TEST_DB_NAME}' no tenía tablas que vaciar."
        fi
    fi

    clean_sandbox_docs

    local running_db=""
    running_db="$(active_backend_db)"
    if [[ "$FLAG_KEEP_ADMIN" -eq 0 && "$running_db" == "$TEST_DB_NAME" ]]; then
        info "Reiniciando backend en '${TEST_DB_NAME}' para recrear el usuario Admin bootstrap..."
        stop_backend
        activate_test_db_mode
        FLAG_NO_BUILD=1
        start_backend
    elif [[ "$FLAG_KEEP_ADMIN" -eq 0 ]]; then
        info "Al iniciar con '$(basename "$0") test-db start' se recreará automáticamente el Admin bootstrap."
    fi
}

test_db_reset() {
    assert_safe_test_db "$TEST_DB_NAME" || return 1
    banner
    section "♻️  RECREANDO BASE DE PRUEBAS '${TEST_DB_NAME}' DESDE CERO"

    if ! pg_is_up; then
        start_postgres || return 1
    fi

    if ! confirm "¿Eliminar y recrear '${TEST_DB_NAME}' desde cero$( [[ $FLAG_KEEP_FILES -eq 0 ]] && echo ' (y borrar DOCS del sandbox)' || echo '' )?"; then
        info "Cancelado."
        return 0
    fi

    local was_on_test=0
    if [[ "$(active_backend_db)" == "$TEST_DB_NAME" ]]; then
        was_on_test=1
        stop_backend
    fi

    terminate_db_connections "$TEST_DB_NAME"
    run_psql_db "postgres" -c "DROP DATABASE IF EXISTS \"${TEST_DB_NAME}\";" >/dev/null
    run_psql_db "postgres" -c "CREATE DATABASE \"${TEST_DB_NAME}\";" >/dev/null
    ok "Base '${TEST_DB_NAME}' recreada completamente limpia."

    clean_sandbox_docs

    if [[ "$was_on_test" -eq 1 ]]; then
        info "Reiniciando backend en '${TEST_DB_NAME}' para aplicar migraciones y bootstrap Admin..."
        activate_test_db_mode
        FLAG_NO_BUILD=1
        start_backend
    else
        info "Ejecuta '$(basename "$0") test-db start' para aplicar migraciones e iniciar pruebas."
    fi
}

test_db_drop() {
    assert_safe_test_db "$TEST_DB_NAME" || return 1
    banner
    section "🗑️  ELIMINANDO BASE DE PRUEBAS '${TEST_DB_NAME}'"

    if ! confirm "¿Eliminar definitivamente la base '${TEST_DB_NAME}'$( [[ $FLAG_KEEP_FILES -eq 0 ]] && echo ' y la carpeta sandbox' || echo '' )?"; then
        info "Cancelado."
        return 0
    fi

    if [[ "$(active_backend_db)" == "$TEST_DB_NAME" ]]; then
        stop_backend
    fi

    if pg_is_up; then
        terminate_db_connections "$TEST_DB_NAME"
        run_psql_db "postgres" -c "DROP DATABASE IF EXISTS \"${TEST_DB_NAME}\";" >/dev/null
        ok "Base '${TEST_DB_NAME}' eliminada."
    else
        warn "PostgreSQL está apagado; solo se limpiará el sandbox en disco."
    fi

    if [[ "$FLAG_KEEP_FILES" -eq 0 && -d "$TEST_SANDBOX_DIR" ]]; then
        rm -rf "$TEST_SANDBOX_DIR"
        ok "Sandbox eliminado: ${TEST_SANDBOX_DIR}"
    fi
}

test_db_use_main() {
    banner
    section "🔄 REGRESANDO BACKEND A LA BASE PRINCIPAL (${MAIN_DB_NAME})"
    local running_db=""
    running_db="$(active_backend_db)"
    if [[ "$running_db" == "$MAIN_DB_NAME" ]]; then
        ok "El backend ya está conectado a la base principal '${MAIN_DB_NAME}'."
        return 0
    fi
    stop_backend
    FLAG_TEST_DB=0
    FLAG_NO_BUILD=1
    start_backend
}

cmd_test_db() {
    local action="${1:-status}"
    case "$action" in
        start|up|encender|on)   test_db_start ;;
        status|estado)          test_db_status ;;
        clean|limpiar|truncate) test_db_clean ;;
        reset|recreate|recrear) test_db_reset ;;
        drop|eliminar|rm)       test_db_drop ;;
        use-main|main|normal)   test_db_use_main ;;
        *)
            err "Subcomando desconocido para 'test-db': '${action}' (usa: start|status|clean|reset|drop|use-main)"
            return 1
            ;;
    esac
}

cmd_doctor() {
    banner
    section "🩺 DIAGNÓSTICO DEL ENTORNO (DOCTOR)"
    local issues=0

    # 1. Sistema operativo
    if [[ "$OS_FAMILY" == "debian" || "$OS_FAMILY" == "fedora" ]]; then
        ok "Sistema soportado: ${OS_NAME} (familia: ${OS_FAMILY}$( [[ $IS_WSL -eq 1 ]] && echo ', WSL' || echo '' ))"
    else
        warn "Distro no reconocida (${OS_NAME}). La instalación automática soporta Debian/Ubuntu/Mint y Fedora."
        issues=$((issues + 1))
    fi

    # 2. Herramientas
    ensure_cargo_in_path
    local cmd
    for cmd in git curl cargo node npm psql pg_isready openssl; do
        if command -v "$cmd" >/dev/null 2>&1; then
            ok "Comando disponible: ${cmd}"
        else
            err "Falta comando: ${cmd}"
            issues=$((issues + 1))
        fi
    done

    if command -v lsof >/dev/null 2>&1 || command -v ss >/dev/null 2>&1; then
        ok "Inspector de puertos disponible (lsof/ss)"
    else
        warn "No se encontró lsof ni ss."
        issues=$((issues + 1))
    fi

    # 3. Versión Node.js
    if command -v node >/dev/null 2>&1; then
        local node_major
        node_major="$(node -v | sed -E 's/^v([0-9]+).*/\1/')"
        if [[ "$node_major" =~ ^[0-9]+$ ]] && [[ "$node_major" -ge 20 ]]; then
            ok "Node.js versión compatible: $(node -v)"
        else
            warn "Node.js $(node -v) es menor a v20 (recomendado: v22 LTS)."
            issues=$((issues + 1))
        fi
    fi

    # 4. Archivo .env
    if [[ -f "$FINITE_ENV" ]]; then
        ok "Archivo .env encontrado: ${FINITE_ENV}"
        if [[ -z "$JWT_SECRET" ]]; then
            warn "JWT_SECRET no está definido en .env (usará clave insegura en development; obligatorio en production)."
            issues=$((issues + 1))
        elif [[ "${#JWT_SECRET}" -lt 32 ]]; then
            warn "JWT_SECRET tiene menos de 32 caracteres (${#JWT_SECRET})."
            issues=$((issues + 1))
        else
            ok "JWT_SECRET configurado (${#JWT_SECRET} caracteres)."
        fi

        if [[ -z "$ADMIN_PASSWORD" ]]; then
            if [[ "$APP_ENV" == "production" ]]; then
                err "ADMIN_PASSWORD no está definido en .env (obligatorio en production)."
                issues=$((issues + 1))
            else
                warn "ADMIN_PASSWORD no está definido en .env (en development usa fallback; ver 'admins --show-dev-creds')."
            fi
        else
            ok "ADMIN_PASSWORD configurado en .env."
        fi
    else
        warn "No existe ${FINITE_ENV}. Ejecuta '$0 install' o copia .env.example."
        issues=$((issues + 1))
    fi

    if [[ -f "$FRONT_ENV" ]]; then
        ok "Env frontend encontrado: ${FRONT_ENV}"
    else
        info "Env frontend no encontrado (${FRONT_ENV}); Vite usará defaults."
    fi

    # 5. PostgreSQL
    if pg_is_up; then
        ok "PostgreSQL escucha en ${DB_HOST}:${DB_PORT}"
        if command -v psql >/dev/null 2>&1; then
            if run_psql -tAc "SELECT 1;" >/dev/null 2>&1; then
                ok "Conexión autenticada a '${DB_NAME}' como '${DB_USER}' exitosa."
            else
                err "Falló la autenticación psql con DATABASE_URL (${DB_USER}@${DB_HOST}:${DB_PORT}/${DB_NAME})."
                issues=$((issues + 1))
                if [[ "$OS_FAMILY" == "fedora" ]]; then
                    info "Sugerencia Fedora: revisa /var/lib/pgsql/data/pg_hba.conf (cambia 'ident' a 'scram-sha-256' en localhost y recarga postgresql)."
                fi
            fi
        fi
    else
        warn "PostgreSQL no está activo en ${DB_HOST}:${DB_PORT}"
        issues=$((issues + 1))
    fi

    if [[ "$OS_FAMILY" == "fedora" ]] && fedora_pg_hba_has_ident --non-interactive; then
        warn "Fedora: /var/lib/pgsql/data/pg_hba.conf usa 'ident' en localhost TCP (bloquea login por contraseña)."
        info "Respaldo y cambio sugerido: sudo cp /var/lib/pgsql/data/pg_hba.conf /var/lib/pgsql/data/pg_hba.conf.bak && ..."
    fi

    # 6. Servicios y endpoints
    if [[ -n "$(get_port_pids "$BACKEND_PORT")" ]]; then
        if check_backend_health >/dev/null 2>&1; then
            ok "Backend responde correctamente en GET http://localhost:${BACKEND_PORT}/api/health"
        else
            warn "Puerto :${BACKEND_PORT} está ocupado pero /api/health no respondió OK."
            issues=$((issues + 1))
        fi
    else
        info "Backend apagado (puerto :${BACKEND_PORT} libre)."
    fi

    if [[ -n "$(get_port_pids "$FRONTEND_PORT")" ]]; then
        if check_frontend_http; then
            ok "Frontend responde en http://localhost:${FRONTEND_PORT}"
        else
            warn "Puerto :${FRONTEND_PORT} está ocupado pero no devolvió HTTP 200."
        fi
    else
        info "Frontend apagado (puerto :${FRONTEND_PORT} libre)."
    fi

    # 7. Firewall en Fedora (informativo)
    if [[ "$OS_FAMILY" == "fedora" ]] && command -v firewall-cmd >/dev/null 2>&1; then
        if systemctl is-active --quiet firewalld 2>/dev/null; then
            info "firewalld está activo. Si necesitas acceso desde LAN/móvil abre ${BACKEND_PORT}/tcp y ${FRONTEND_PORT}/tcp."
        fi
    fi

    # 8. Espacio en disco
    local avail_gb
    avail_gb="$(df -BG "$PROJECTS_DIR" 2>/dev/null | awk 'NR==2{gsub(/G/,"",$4); print $4}' || echo "")"
    if [[ "$avail_gb" =~ ^[0-9]+$ ]]; then
        if [[ "$avail_gb" -lt 3 ]]; then
            warn "Poco espacio libre en ${PROJECTS_DIR}: ${avail_gb}G (cargo build puede requerir varios GB)."
            issues=$((issues + 1))
        else
            ok "Espacio libre en disco: ${avail_gb}G"
        fi
    fi

    printf "\n"
    if [[ "$issues" -eq 0 ]]; then
        ok "Diagnóstico completado sin problemas críticos."
    else
        warn "Diagnóstico completado con ${issues} observación(es)."
    fi
    printf "\n"
}

# ==============================================================================
# 8. INSTALADOR MULTI-DISTRO (DEBIAN/UBUNTU/MINT + FEDORA/RHEL)
# ==============================================================================
install_system_packages() {
    section "1. Instalando paquetes base del sistema (${OS_FAMILY})"
    case "$OS_FAMILY" in
        debian)
            sudo apt-get update -y
            sudo apt-get install -y \
                curl wget git build-essential pkg-config libssl-dev \
                lsof iproute2 libclang-dev postgresql postgresql-contrib openssl
            ;;
        fedora)
            sudo dnf install -y \
                curl wget git gcc gcc-c++ make pkgconf-pkg-config openssl-devel \
                clang-devel lsof iproute postgresql-server postgresql-contrib openssl
            ;;
        *)
            err "Distro no soportada automáticamente: ${OS_NAME}"
            info "Instala manualmente: git, curl, gcc/g++, make, pkg-config, openssl-dev, clang-dev, postgresql, lsof, Rust y Node.js 20+."
            return 1
            ;;
    esac
    ok "Paquetes base instalados."
}

install_rust() {
    section "2. Verificando / instalando Rust y Cargo"
    ensure_cargo_in_path
    if command -v cargo >/dev/null 2>&1; then
        ok "Cargo ya disponible: $(cargo --version)"
        return 0
    fi
    info "Instalando rustup..."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
    ensure_cargo_in_path
    ok "Rust instalado: $(cargo --version)"
}

install_node() {
    section "3. Verificando / instalando Node.js & npm"
    local need_node=0
    if ! command -v node >/dev/null 2>&1; then
        need_node=1
    else
        local major
        major="$(node -v | sed -E 's/^v([0-9]+).*/\1/')"
        if [[ ! "$major" =~ ^[0-9]+$ ]] || [[ "$major" -lt 20 ]]; then
            warn "Node.js actual ($(node -v)) es anterior a v20."
            need_node=1
        fi
    fi

    if [[ "$need_node" -eq 0 ]]; then
        ok "Node.js: $(node -v) | npm: $(npm -v)"
        return 0
    fi

    case "$OS_FAMILY" in
        debian)
            info "Instalando Node.js 22 LTS desde NodeSource..."
            curl -fsSL https://deb.nodesource.com/setup_22.x | sudo -E bash -
            sudo apt-get install -y nodejs
            ;;
        fedora)
            info "Instalando Node.js desde repositorios de Fedora (dnf)..."
            sudo dnf install -y nodejs npm
            local fmajor
            fmajor="$(node -v | sed -E 's/^v([0-9]+).*/\1/')"
            if [[ "$fmajor" =~ ^[0-9]+$ ]] && [[ "$fmajor" -lt 20 ]]; then
                warn "Fedora instaló Node $(node -v). Se recomienda Node 20+ (ej. vía nvm o NodeSource RPM)."
            fi
            ;;
    esac
    ok "Node.js listo: $(node -v)"
}

configure_postgres() {
    section "4. Configurando PostgreSQL"
    if [[ "$OS_FAMILY" == "fedora" ]] && ! sudo test -f /var/lib/pgsql/data/PG_VERSION 2>/dev/null; then
        info "Inicializando clúster PostgreSQL en Fedora..."
        sudo postgresql-setup --initdb
    fi

    if command -v systemctl >/dev/null 2>&1 && [[ -d /run/systemd/system ]]; then
        sudo systemctl enable --now postgresql || true
    elif command -v service >/dev/null 2>&1; then
        sudo service postgresql start || true
    fi

    # En Fedora, ofrecer configurar scram-sha-256 en lugar de ident para TCP localhost
    if [[ "$OS_FAMILY" == "fedora" ]] && fedora_pg_hba_has_ident; then
        warn "Fedora usa 'ident' por defecto en pg_hba.conf para localhost TCP."
        info "Esto impide conectar con postgres://postgres:postgres@localhost:5432/postgres."
        if confirm "¿Deseas respaldar pg_hba.conf y cambiar 'ident' -> 'scram-sha-256' en localhost?"; then
            local hba="/var/lib/pgsql/data/pg_hba.conf"
            sudo cp "$hba" "${hba}.bak.$(date +%Y%m%d%H%M%S)"
            sudo sed -i -E \
                's/^(host[[:space:]]+all[[:space:]]+all[[:space:]]+(127\.0\.0\.1\/32|::1\/128)[[:space:]]+)ident/\1scram-sha-256/' \
                "$hba"
            sudo systemctl reload postgresql
            ok "pg_hba.conf actualizado (con respaldo) y PostgreSQL recargado."
        else
            info "Se dejó pg_hba.conf sin cambios."
        fi
    fi

    local target_pass="${DB_PASS:-postgres}"
    local escaped_pass="${target_pass//\'/\'\'}"
    if pg_is_up; then
        info "Asegurando rol '${DB_USER}' y base de datos '${DB_NAME}'..."
        sudo -u postgres psql -c "ALTER USER \"${DB_USER}\" WITH PASSWORD '${escaped_pass}';" >/dev/null 2>&1 || true
        if [[ "$DB_NAME" != "postgres" ]]; then
            sudo -u postgres createdb "$DB_NAME" >/dev/null 2>&1 || true
        fi
        ok "PostgreSQL activo en ${DB_HOST}:${DB_PORT}."
    else
        warn "PostgreSQL aún no responde en ${DB_HOST}:${DB_PORT}."
    fi
}

setup_env_file() {
    if [[ -f "$FINITE_ENV" ]]; then
        info "Se conserva el archivo existente: ${FINITE_ENV}"
        return 0
    fi

    local generated_secret="cambia-esta-clave-en-desarrollo-y-produccion"
    if command -v openssl >/dev/null 2>&1; then
        generated_secret="$(openssl rand -hex 32)"
    fi

    if [[ -f "$FINITE_ENV_EXAMPLE" ]]; then
        cp "$FINITE_ENV_EXAMPLE" "$FINITE_ENV"
        sed -i "s|^JWT_SECRET=.*|JWT_SECRET=${generated_secret}|" "$FINITE_ENV"
    else
        cat > "$FINITE_ENV" <<EOF
APP_ENV=development
DATABASE_URL=postgres://postgres:postgres@localhost:5432/postgres
JWT_SECRET=${generated_secret}
ADMIN_EMAIL=admin@okupo.com
ADMIN_PASSWORD=admin123
ALLOWED_ORIGINS=http://localhost:5173,http://127.0.0.1:5173
PUBLIC_APP_URL=http://localhost:5173
EOF
    fi
    chmod 600 "$FINITE_ENV"
    ok "Creado ${FINITE_ENV} con JWT_SECRET aleatorio (permisos 600)."
    load_env_file
}

cmd_install() {
    banner
    printf "%b  📦 INSTALACIÓN COMPLETA DE OKUPO + FINIT (%s)  %b\n" "$BG_CYAN" "$OS_FAMILY" "$C_RESET"

    mkdir -p "$PROJECTS_DIR" "$PIDS_DIR"
    install_system_packages
    install_rust
    install_node
    configure_postgres

    section "5. Repositorios, .env y dependencias"
    if [[ ! -d "$DIR_FINITE" ]]; then
        info "Clonando backend desde ${REPO_BACKEND_URL}..."
        git clone "$REPO_BACKEND_URL" "$DIR_FINITE"
    fi
    setup_env_file
    build_backend

    if [[ ! -d "$DIR_FRONT" ]]; then
        info "Clonando frontend desde ${REPO_FRONTEND_URL}..."
        git clone "$REPO_FRONTEND_URL" "$DIR_FRONT"
    fi
    info "Instalando dependencias npm en ${DIR_FRONT}..."
    (cd "$DIR_FRONT" && npm install)
    ok "Dependencias de frontend instaladas."

    printf "\n%b  🎉 INSTALACIÓN COMPLETADA EXITOSAMENTE  %b\n" "$BG_GREEN" "$C_RESET"
    printf "\n  Siguiente paso:\n"
    printf "    • Diagnóstico:  %b%s doctor%b\n" "$C_CYAN" "$(basename "$0")" "$C_RESET"
    printf "    • Encender:     %b%s start%b\n" "$C_CYAN" "$(basename "$0")" "$C_RESET"
    printf "    • Ver admins:   %b%s admins%b\n\n" "$C_CYAN" "$(basename "$0")" "$C_RESET"
}

# ==============================================================================
# 9. AYUDA HUMANA Y MENÚ INTERACTIVO
# ==============================================================================
cmd_help() {
    local self
    self="$(basename "$0")"
    banner
    cat <<EOF

USO:
  ${self} <comando> [objetivo] [opciones]

COMANDOS PRINCIPALES:
  start   [all|backend|frontend|db]   Inicia el stack (por defecto: backend + frontend + db).
                                      Aliases: -x, --execute, encender, on, up
  stop    [all|backend|frontend|db]   Detiene servicios con SIGTERM limpio.
                                      Aliases: -k, --kill, apagar, off, down
  stop-all                            Detiene backend, frontend y también PostgreSQL.
  restart [all|backend|frontend|db]   Reinicia el objetivo indicado.
  status                              Muestra estado de PostgreSQL, backend (/api/health) y frontend.
                                      Aliases: -s, --status, estado
  logs    [backend|frontend|all]      Sigue los logs en vivo (por defecto: backend).
  build                               Compila Finite (falla explícitamente si hay error).
  install                             Instala dependencias y configura Debian/Ubuntu/Mint o Fedora.
                                      Aliases: -i, --install, instalar

UTILIDADES SYSADMIN:
  admins                              Muestra cuentas con rol Admin en PostgreSQL y config bootstrap.
                                      Aliases: admin, adminokupo, cuentas-admin
  doctor                              Diagnostica distro, herramientas, .env, PostgreSQL y puertos.
  menu                                Abre el menú interactivo en terminal.
  help                                Muestra esta ayuda humana (-h, --help).

BASE DE DATOS DE PRUEBAS MANUALES (E2E SANDBOX):
  test-db start                       Crea '${TEST_DB_NAME}' (si falta) y levanta backend+frontend
                                      aislados (uploads en ${TEST_SANDBOX_DIR}/DOCS).
  test-db status                      Muestra estado, conteo de filas y archivos del sandbox.
  test-db clean                       Vacía tablas y borra uploads del sandbox (conserva migraciones).
  test-db reset                       Elimina y recrea '${TEST_DB_NAME}' desde cero (reaplica migraciones).
  test-db drop                        Elimina '${TEST_DB_NAME}' y la carpeta sandbox.
  test-db use-main                    Detiene el backend de pruebas y regresa a '${MAIN_DB_NAME}'.

OPCIONES:
  --test-db         Ejecuta 'start', 'restart' o 'admins' contra '${TEST_DB_NAME}'.
  --test-db-name N  Cambia el nombre de la DB de pruebas (default: okupo_test_db).
  --keep-files      En 'test-db clean|reset|drop', conserva los archivos subidos del sandbox.
  --keep-admin      En 'test-db clean', conserva las cuentas con rol Admin.
  --no-build        Al iniciar backend, usa el binario existente sin recompilar.
  --offline         Pasa --offline a cargo build.
  --release         Compila/ejecuta Finite en modo release.
  --show-dev-creds  En 'admins', muestra la contraseña fallback si estás en development sin ADMIN_PASSWORD.
  -n, --lines N     Número de líneas previas en 'logs' (default: 50).
  -y, --yes         Acepta confirmaciones automáticamente en 'install' y 'test-db'.
  --no-color        Desactiva colores ANSI.

EJEMPLOS RÁPIDOS:
  ./${self} install                  # Primera instalación en Fedora o Debian/Ubuntu
  ./${self} doctor                   # Verifica si todo está sano antes de arrancar
  ./${self} start                    # Enciende DB + Finite + Okupo Frontend
  ./${self} test-db start            # Levanta todo contra '${TEST_DB_NAME}' (sin tocar tu DB principal)
  ./${self} test-db clean -y         # Limpia usuarios/pruebas y borra DOCS del sandbox
  ./${self} test-db reset -y         # Recrea la DB de pruebas desde cero
  ./${self} admins --test-db         # Lista admins en la DB de pruebas
  ./${self} test-db use-main         # Regresa el backend a tu DB principal
  ./${self} start backend --offline  # Enciende solo el backend sin internet
  ./${self} logs all                 # Sigue logs de backend y frontend a la vez
  ./${self} stop-all                 # Apaga backend, frontend y PostgreSQL

TIP:
  Puedes enlazarlo globalmente con:
    ln -sf "${DIR_FINITE}/${self}" ~/.local/bin/okupo-finit

EOF
}

cmd_menu() {
    while true; do
        clear
        cmd_status
        printf "%b¿Qué deseas hacer?%b\n" "${C_BOLD}${C_WHITE}" "$C_RESET"
        printf "  %b1)%b Encender TODO (DB + Backend + Frontend)\n" "$C_GREEN" "$C_RESET"
        printf "  %b2)%b Encender solo Backend (+ DB)\n" "$C_GREEN" "$C_RESET"
        printf "  %b3)%b Reiniciar Backend\n" "$C_YELLOW" "$C_RESET"
        printf "  %b4)%b Apagar Backend + Frontend\n" "$C_RED" "$C_RESET"
        printf "  %b5)%b Apagar TODO (+ PostgreSQL)\n" "$C_MAGENTA" "$C_RESET"
        printf "  %b6)%b Ver logs de Backend en vivo\n" "$C_CYAN" "$C_RESET"
        printf "  %b7)%b Ver cuentas Admin (adminokupo)\n" "$C_CYAN" "$C_RESET"
        printf "  %b8)%b Ejecutar diagnóstico (doctor)\n" "$C_WHITE" "$C_RESET"
        printf "  %b9)%b Instalar / reparar entorno (Debian/Fedora)\n" "$C_WHITE" "$C_RESET"
        printf "  %bt)%b Iniciar entorno en DB de pruebas (%s)\n" "$C_MAGENTA" "$C_RESET" "$TEST_DB_NAME"
        printf "  %bc)%b Limpiar DB de pruebas (%s)\n" "$C_MAGENTA" "$C_RESET" "$TEST_DB_NAME"
        printf "  %br)%b Recrear DB de pruebas desde cero\n" "$C_MAGENTA" "$C_RESET"
        printf "  %b0)%b Salir\n\n" "$C_DIM" "$C_RESET"

        local opt=""
        read -r -p "Selecciona una opción [0-9, t/c/r]: " opt
        case "$opt" in
            1) cmd_start all || true; read -r -p "Presiona Enter para continuar..." ;;
            2) cmd_start backend || true; read -r -p "Presiona Enter para continuar..." ;;
            3) cmd_restart backend || true; read -r -p "Presiona Enter para continuar..." ;;
            4) cmd_stop all || true; read -r -p "Presiona Enter para continuar..." ;;
            5) cmd_stop_all || true; read -r -p "Presiona Enter para continuar..." ;;
            6) cmd_logs backend || true ;;
            7) cmd_admins || true; read -r -p "Presiona Enter para continuar..." ;;
            8) cmd_doctor || true; read -r -p "Presiona Enter para continuar..." ;;
            9) cmd_install || true; read -r -p "Presiona Enter para continuar..." ;;
            t|T) test_db_start || true; read -r -p "Presiona Enter para continuar..." ;;
            c|C) test_db_clean || true; read -r -p "Presiona Enter para continuar..." ;;
            r|R) test_db_reset || true; read -r -p "Presiona Enter para continuar..." ;;
            0) printf "\n¡Hasta luego!\n\n"; exit 0 ;;
            *) warn "Opción inválida."; sleep 0.8 ;;
        esac
    done
}

# ==============================================================================
# 10. PARSEO DE ARGUMENTOS Y DESPACHO
# ==============================================================================
main() {
    local positional=()
    while [[ $# -gt 0 ]]; do
        case "$1" in
            --no-color)        FLAG_NO_COLOR=1; shift ;;
            --no-build)        FLAG_NO_BUILD=1; shift ;;
            --offline)         FLAG_OFFLINE=1; shift ;;
            --release)         FLAG_RELEASE=1; shift ;;
            --show-dev-creds)  FLAG_SHOW_DEV_CREDS=1; shift ;;
            --test-db)         FLAG_TEST_DB=1; shift ;;
            --test-db-name)
                shift
                TEST_DB_NAME="${1:-}"
                shift
                ;;
            --keep-files)      FLAG_KEEP_FILES=1; shift ;;
            --keep-admin)      FLAG_KEEP_ADMIN=1; shift ;;
            -y|--yes)          FLAG_YES=1; shift ;;
            -n|--lines)
                shift
                LOG_LINES="${1:-50}"
                [[ "$LOG_LINES" =~ ^[0-9]+$ ]] || { err "Valor inválido para --lines"; exit 1; }
                shift
                ;;
            -h|--help|help|ayuda)
                setup_colors; detect_os; load_env_file; cmd_help; exit 0 ;;
            -i|--install)      positional+=("install"); shift ;;
            -x|--execute)      positional+=("start"); shift ;;
            -k|--kill)         positional+=("stop"); shift ;;
            -s|--status)       positional+=("status"); shift ;;
            --admins)          positional+=("admins"); shift ;;
            --)
                shift
                while [[ $# -gt 0 ]]; do positional+=("$1"); shift; done
                ;;
            -*)
                setup_colors
                err "Opción desconocida: $1 (usa --help)"
                exit 1
                ;;
            *)
                positional+=("$1"); shift ;;
        esac
    done

    setup_colors
    detect_os
    load_env_file

    local cmd="${positional[0]:-}"
    local target="${positional[1]:-}"

    if [[ -z "$cmd" ]]; then
        if [[ -t 0 && -t 1 ]]; then
            cmd_menu
        else
            cmd_help
        fi
        exit 0
    fi

    if [[ "$FLAG_TEST_DB" -eq 1 && "$cmd" != "test-db" && "$cmd" != "testdb" && "$cmd" != "sandbox" ]]; then
        activate_test_db_mode || exit 1
    fi

    case "$cmd" in
        start|encender|on|up|run)
            cmd_start "${target:-all}" ;;
        stop|apagar|off|down|kill)
            cmd_stop "${target:-all}" ;;
        stop-all|apagar-todo)
            cmd_stop_all ;;
        restart|reiniciar)
            cmd_restart "${target:-all}" ;;
        status|estado)
            cmd_status ;;
        logs|log)
            cmd_logs "${target:-backend}" ;;
        build|compilar)
            banner; build_backend ;;
        install|instalar)
            cmd_install ;;
        admins|admin|adminokupo|cuentas-admin)
            cmd_admins ;;
        test-db|testdb|sandbox)
            cmd_test_db "${target:-status}" ;;
        doctor|diag|diagnostico|check)
            cmd_doctor ;;
        menu)
            cmd_menu ;;
        *)
            err "Comando desconocido: '${cmd}'"
            cmd_help
            exit 1
            ;;
    esac
}

main "$@"
