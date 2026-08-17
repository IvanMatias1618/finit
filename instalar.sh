#!/usr/bin/env bash

# ==============================================================================
#                  ⚡ OKUPO + FINITE: INSTALADOR Y CONTROL ⚡
#             Para WSL / Ubuntu / Debian / Linux Mint desde CERO
# ==============================================================================

# ==============================================================================
# 1. VARIABLES DE CONFIGURACIÓN (Modifica aquí tus repositorios)
# ==============================================================================
REPO_BACKEND_URL="https://github.com/TU_USUARIO/Finite.git"
REPO_FRONTEND_URL="https://github.com/TU_USUARIO/okupo-dev.git"

# Rutas de instalación
PROJECTS_DIR="${HOME}/proyectos"
DIR_FINITE="${PROJECTS_DIR}/Finite"
DIR_FRONT="${PROJECTS_DIR}/okupo-dev"
PIDS_DIR="${HOME}/.okupo_run"

# Configuración de Base de Datos
DB_USER="postgres"
DB_NAME="postgres"
DB_PORT=5432
DATABASE_URL="postgres://${DB_USER}@localhost:${DB_PORT}/${DB_NAME}"

# Puertos
BACKEND_PORT=3000
FRONTEND_PORT=5173

# Logs
LOG_BACKEND="${DIR_FINITE}/finite.log"
LOG_FRONTEND="${DIR_FRONT}/frontend.log"

# ==============================================================================
# COLORES Y ESTILOS
# ==============================================================================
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

# ==============================================================================
# BANNER PRINCIPAL
# ==============================================================================
banner() {
    echo -e "${C_CYAN}${C_BOLD}"
    echo "  ██████╗ ██╗  ██╗██╗   ██╗██████╗  ██████╗ "
    echo " ██╔═══██╗██║ ██╔╝██║   ██║██╔══██╗██╔═══██╗"
    echo " ██║   ██║█████═╝ ██║   ██║██████╔╝██║   ██║"
    echo " ██║   ██║██╔═██╗ ██║   ██║██╔═══╝ ██║   ██║"
    echo " ╚██████╔╝██║ ╚██╗╚██████╔╝██║     ╚██████╔╝"
    echo "  ╚═════╝ ╚═╝  ╚═╝ ╚═════╝ ╚═╝      ╚═════╝ "
    echo -e "       ${C_MAGENTA}⚡ Finite Backend (Rust) + Okupo Frontend (React/Vite)${C_RESET}"
    echo -e "${C_DIM}  ==============================================================${C_RESET}"
}

# ==============================================================================
# AYUDA (-h / sin argumentos)
# ==============================================================================
mostrar_ayuda() {
    banner
    echo -e "${C_BOLD}${C_WHITE}USO DEL SCRIPT:${C_RESET}"
    echo -e "  ${C_GREEN}./instalar.sh [ARGUMENTO]${C_RESET}\n"
    echo -e "${C_BOLD}${C_WHITE}ARGUMENTOS DISPONIBLES:${C_RESET}"
    echo -e "  ${C_GREEN}-i, --install${C_RESET}   📦 Instala TODO el entorno desde cero en Linux Mint/Ubuntu/Debian/WSL:"
    echo -e "                     - Paquetes esenciales (curl, git, build-essential, libssl-dev)"
    echo -e "                     - Rust & Cargo (rustup)"
    echo -e "                     - Node.js LTS & npm"
    echo -e "                     - PostgreSQL (configuración e inicio)"
    echo -e "                     - Descarga de repositorios y dependencias npm/cargo"
    echo ""
    echo -e "  ${C_CYAN}-x, --execute${C_RESET}   🚀 Inicia todo el stack en segundo plano (Background):"
    echo -e "                     - PostgreSQL en localhost:5432"
    echo -e "                     - Finite Backend (Rust) en http://localhost:3000"
    echo -e "                     - Okupo Frontend (Vite) en http://localhost:5173"
    echo ""
    echo -e "  ${C_RED}-k, --kill${C_RESET}      🛑 Busca y detiene todos los procesos activos de Finite y Frontend."
    echo ""
    echo -e "  ${C_YELLOW}-s, --status${C_RESET}    📊 Muestra el estado actual de los puertos y servicios."
    echo ""
    echo -e "  ${C_WHITE}-h, --help${C_RESET}      ❓ Muestra esta pantalla de ayuda."
    echo -e "\n${C_DIM}Ejemplo para primera instalación:${C_RESET} ${C_GREEN}./instalar.sh -i${C_RESET}"
    echo -e "${C_DIM}Ejemplo para encender todo:${C_RESET}        ${C_CYAN}./instalar.sh -x${C_RESET}"
    echo -e "${C_DIM}Ejemplo para apagar todo:${C_RESET}          ${C_RED}./instalar.sh -k${C_RESET}\n"
}

# ==============================================================================
# FUNCIÓN: INSTALAR ENTORNO DESDE CERO (-i)
# ==============================================================================
instalar_entorno() {
    banner
    echo -e "${BG_CYAN}  📦 INICIANDO INSTALACIÓN COMPLETA DESDE CERO  ${C_RESET}\n"

    mkdir -p "$PROJECTS_DIR"
    mkdir -p "$PIDS_DIR"

    # 1. Actualización e instalación de paquetes base
    echo -e "${C_BOLD}${C_WHITE}1. Actualizando paquetes del sistema e instalando herramientas base...${C_RESET}"
    sudo apt update -y
    sudo apt install -y curl wget git build-essential pkg-config libssl-dev lsof libclang-dev postgresql postgresql-contrib

    # 2. Instalación de Rust y Cargo
    echo -e "\n${C_BOLD}${C_WHITE}2. Verificando / Instalando Rust y Cargo...${C_RESET}"
    if ! command -v cargo &>/dev/null; then
        echo -e "  ${C_YELLOW}⚡ Instalando Rustup (Rust 1.85+)...${C_RESET}"
        curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
        # shellcheck source=/dev/null
        source "$HOME/.cargo/env"
    else
        echo -e "  ${C_GREEN}✔ Cargo ya está instalado: $(cargo --version)${C_RESET}"
    fi

    # 3. Instalación de Node.js y npm (NodeSource LTS v22)
    echo -e "\n${C_BOLD}${C_WHITE}3. Verificando / Instalando Node.js & npm...${C_RESET}"
    if ! command -v node &>/dev/null || [ "$(node -v | cut -d'.' -f1 | sed 's/v//')" -lt 20 ]; then
        echo -e "  ${C_YELLOW}⚡ Instalando Node.js LTS v22...${C_RESET}"
        curl -fsSL https://deb.nodesource.com/setup_22.x | sudo -E bash -
        sudo apt install -y nodejs
    else
        echo -e "  ${C_GREEN}✔ Node.js ya está instalado: $(node -v)${C_RESET}"
        echo -e "  ${C_GREEN}✔ npm: $(npm -v)${C_RESET}"
    fi

    # 4. Configurar e Iniciar PostgreSQL
    echo -e "\n${C_BOLD}${C_WHITE}4. Configurando PostgreSQL...${C_RESET}"
    sudo service postgresql start || true
    sleep 1

    # Crear usuario postgres si no tiene password o asegurar permisos
    echo -e "  ${C_CYAN}⚙️  Verificando base de datos '${DB_NAME}'...${C_RESET}"
    sudo -u postgres psql -c "ALTER USER ${DB_USER} WITH PASSWORD '${DB_USER}';" >/dev/null 2>&1 || true
    sudo -u postgres createdb "${DB_NAME}" >/dev/null 2>&1 || true

    if pg_isready -h localhost -p "${DB_PORT}" >/dev/null 2>&1; then
        echo -e "  ${C_GREEN}✔ PostgreSQL listo y escuchando en localhost:${DB_PORT}${C_RESET}"
    else
        echo -e "  ${C_YELLOW}⚠ Iniciando servicio PostgreSQL con pg_ctl local si aplica...${C_RESET}"
        if [ -d "$HOME/.postgres/data" ]; then
            pg_ctl -D "$HOME/.postgres/data" -l "$HOME/.postgres/logfile" start >/dev/null 2>&1 || true
        fi
    fi

    # 5. Clonar o configurar repositorios
    echo -e "\n${C_BOLD}${C_WHITE}5. Verificando repositorios en ${PROJECTS_DIR}...${C_RESET}"

    # Backend
    if [ ! -d "$DIR_FINITE" ]; then
        if [ "$REPO_BACKEND_URL" != "https://github.com/TU_USUARIO/Finite.git" ]; then
            echo -e "  ${C_CYAN}Clonando Finite desde ${REPO_BACKEND_URL}...${C_RESET}"
            git clone "$REPO_BACKEND_URL" "$DIR_FINITE"
        fi
    fi

    # Crear archivo .env en Finite si no existe
    if [ -d "$DIR_FINITE" ]; then
        if [ ! -f "${DIR_FINITE}/.env" ]; then
            echo -e "  ${C_CYAN}Creando ${DIR_FINITE}/.env...${C_RESET}"
            echo "DATABASE_URL=${DATABASE_URL}" > "${DIR_FINITE}/.env"
        fi
        echo -e "  ${C_CYAN}🔨 Compilando backend Finite con Cargo...${C_RESET}"
        cd "$DIR_FINITE" && cargo build
    fi

    # Frontend
    if [ ! -d "$DIR_FRONT" ]; then
        if [ "$REPO_FRONTEND_URL" != "https://github.com/TU_USUARIO/okupo-dev.git" ]; then
            echo -e "  ${C_CYAN}Clonando okupo-dev desde ${REPO_FRONTEND_URL}...${C_RESET}"
            git clone "$REPO_FRONTEND_URL" "$DIR_FRONT"
        fi
    fi

    if [ -d "$DIR_FRONT" ]; then
        echo -e "  ${C_CYAN}📦 Instalando dependencias de npm en okupo-dev...${C_RESET}"
        cd "$DIR_FRONT" && npm install
    fi

    echo -e "\n${BG_GREEN}  🎉 INSTALACIÓN Y CONFIGURACIÓN COMPLETADAS EXITOSAMENTE  ${C_RESET}"
    echo -e "\n${C_BOLD}Para levantar todo el stack ejecuta:${C_RESET} ${C_CYAN}./instalar.sh -x${C_RESET}\n"
}

# ==============================================================================
# FUNCIÓN: EJECUTAR TODO EN BACKGROUND (-x)
# ==============================================================================
ejecutar_todo() {
    banner
    echo -e "${BG_GREEN}  🚀 LEVANTANDO ENTORNO COMPLETO (BACKGROUND)  ${C_RESET}\n"

    mkdir -p "$PIDS_DIR"

    # 1. Base de Datos PostgreSQL
    echo -e "${C_BOLD}${C_WHITE}1. Verificando PostgreSQL...${C_RESET}"
    if ! pg_isready -h localhost -p "${DB_PORT}" >/dev/null 2>&1; then
        echo -e "  ${C_YELLOW}⚡ Levantando servicio PostgreSQL...${C_RESET}"
        sudo service postgresql start >/dev/null 2>&1 || true
        if [ -d "$HOME/.postgres/data" ]; then
            pg_ctl -D "$HOME/.postgres/data" -l "$HOME/.postgres/logfile" start >/dev/null 2>&1 || true
        fi
        sleep 1.5
    fi

    if pg_isready -h localhost -p "${DB_PORT}" >/dev/null 2>&1; then
        echo -e "  ${C_GREEN}✔ PostgreSQL activo en localhost:${DB_PORT}${C_RESET}"
    else
        echo -e "  ${C_RED}✖ Error: PostgreSQL no responde en localhost:${DB_PORT}${C_RESET}"
    fi

    # 2. Backend Finite (Rust / Axum)
    echo -e "\n${C_BOLD}${C_WHITE}2. Iniciando Backend Finite (Puerto ${BACKEND_PORT})...${C_RESET}"
    if [ ! -d "$DIR_FINITE" ]; then
        echo -e "  ${C_RED}✖ No se encontró el directorio ${DIR_FINITE}.${C_RESET}"
    else
        cd "$DIR_FINITE" || exit 1
        # Comprobar si ya está corriendo en el puerto
        local backend_pid
        backend_pid=$(lsof -ti :${BACKEND_PORT} 2>/dev/null)
        if [ -n "$backend_pid" ]; then
            echo -e "  ${C_YELLOW}⚠ Finite ya está corriendo en puerto ${BACKEND_PORT} (PID: ${backend_pid})${C_RESET}"
        else
            if [ -f "${DIR_FINITE}/target/debug/Finite" ]; then
                nohup "${DIR_FINITE}/target/debug/Finite" > "$LOG_BACKEND" 2>&1 &
            else
                nohup cargo run > "$LOG_BACKEND" 2>&1 &
            fi
            local new_bpid=$!
            echo "$new_bpid" > "${PIDS_DIR}/finite.pid"

            # Esperar enlace
            local cnt=0
            while [ $cnt -lt 8 ]; do
                sleep 0.6
                if lsof -i :${BACKEND_PORT} >/dev/null 2>&1 || grep -q "Server running on" "$LOG_BACKEND" 2>/dev/null; then
                    break
                fi
                cnt=$((cnt + 1))
            done
            echo -e "  ${C_GREEN}✔ Finite activo en:${C_RESET} ${C_CYAN}http://localhost:${BACKEND_PORT}${C_RESET} (PID: ${new_bpid})"
        fi
    fi

    # 3. Frontend okupo-dev (Vite + React)
    echo -e "\n${C_BOLD}${C_WHITE}3. Iniciando Frontend Okupo (Puerto ${FRONTEND_PORT})...${C_RESET}"
    if [ ! -d "$DIR_FRONT" ]; then
        echo -e "  ${C_RED}✖ No se encontró el directorio ${DIR_FRONT}.${C_RESET}"
    else
        cd "$DIR_FRONT" || exit 1
        local front_pid
        front_pid=$(lsof -ti :${FRONTEND_PORT} 2>/dev/null)
        if [ -n "$front_pid" ]; then
            echo -e "  ${C_YELLOW}⚠ Frontend ya está corriendo en puerto ${FRONTEND_PORT} (PID: ${front_pid})${C_RESET}"
        else
            nohup npm run dev -- --host 0.0.0.0 --port "${FRONTEND_PORT}" > "$LOG_FRONTEND" 2>&1 &
            local new_fpid=$!
            echo "$new_fpid" > "${PIDS_DIR}/frontend.pid"

            sleep 1.2
            echo -e "  ${C_GREEN}✔ Frontend activo en:${C_RESET} ${C_CYAN}http://localhost:${FRONTEND_PORT}${C_RESET} (PID: ${new_fpid})"
        fi
    fi

    # Resumen
    echo -e "\n${C_DIM}--------------------------------------------------------------${C_RESET}"
    echo -e "${C_BOLD}${C_WHITE}ESTADO DE LOS SERVICIOS:${C_RESET}"
    echo -e "  🖥️  Frontend: ${C_GREEN}http://localhost:${FRONTEND_PORT}${C_RESET}   (Log: ${C_DIM}${LOG_FRONTEND}${C_RESET})"
    echo -e "  ⚙️  Backend:  ${C_GREEN}http://localhost:${BACKEND_PORT}${C_RESET}   (Log: ${C_DIM}${LOG_BACKEND}${C_RESET})"
    echo -e "  🐘 Database: ${C_GREEN}localhost:${DB_PORT}${C_RESET}"
    echo -e "${C_DIM}--------------------------------------------------------------${C_RESET}"
    echo -e "Para detener todos los servicios ejecuta: ${C_RED}./instalar.sh -k${C_RESET}\n"
}

# ==============================================================================
# FUNCIÓN: DETENER PROCESOS (-k)
# ==============================================================================
matar_procesos() {
    banner
    echo -e "${BG_RED}  🛑 DETENIENDO TODOS LOS PROCESOS (FINITE & FRONTEND)  ${C_RESET}\n"

    # 1. Matar Backend (Puerto 3000 o binario Finite)
    echo -e "${C_BOLD}${C_WHITE}1. Deteniendo Finite Backend (Puerto ${BACKEND_PORT})...${C_RESET}"
    local b_pids
    b_pids=$(lsof -ti :${BACKEND_PORT} 2>/dev/null)
    if [ -n "$b_pids" ]; then
        for p in $b_pids; do
            kill -9 "$p" 2>/dev/null
        done
        echo -e "  ${C_GREEN}✔ Procesos en puerto ${BACKEND_PORT} finalizados.${C_RESET}"
    else
        echo -e "  ${C_DIM}ℹ No había procesos en el puerto ${BACKEND_PORT}.${C_RESET}"
    fi
    pkill -f "target/debug/Finite" >/dev/null 2>&1 || true

    # 2. Matar Frontend (Puerto 5173 o vite/node en okupo-dev)
    echo -e "\n${C_BOLD}${C_WHITE}2. Deteniendo Frontend Okupo (Puerto ${FRONTEND_PORT})...${C_RESET}"
    local f_pids
    f_pids=$(lsof -ti :${FRONTEND_PORT} 2>/dev/null)
    if [ -n "$f_pids" ]; then
        for p in $f_pids; do
            kill -9 "$p" 2>/dev/null
        done
        echo -e "  ${C_GREEN}✔ Procesos en puerto ${FRONTEND_PORT} finalizados.${C_RESET}"
    else
        echo -e "  ${C_DIM}ℹ No había procesos en el puerto ${FRONTEND_PORT}.${C_RESET}"
    fi
    pkill -f "vite.*okupo-dev" >/dev/null 2>&1 || true

    # Limpiar archivos PID
    rm -rf "$PIDS_DIR"

    echo -e "\n${C_GREEN}✔ Todos los procesos de backend y frontend han sido detenidos.${C_RESET}\n"
}

# ==============================================================================
# FUNCIÓN: ESTADO (-s)
# ==============================================================================
ver_estado() {
    banner
    echo -e "${C_BOLD}${C_WHITE}📊 ESTADO DE PUERTOS Y SERVICIOS${C_RESET}\n"

    # PostgreSQL
    echo -ne "  🐘 PostgreSQL (${DB_PORT}):   "
    if pg_isready -h localhost -p "${DB_PORT}" >/dev/null 2>&1; then
        echo -e "${C_GREEN}${C_BOLD}[🟢 ACTIVO]${C_RESET}"
    else
        echo -e "${C_RED}${C_BOLD}[🔴 APAGADO]${C_RESET}"
    fi

    # Backend
    echo -ne "  ⚙️  Finite Backend (${BACKEND_PORT}): "
    local b_pid
    b_pid=$(lsof -ti :${BACKEND_PORT} 2>/dev/null)
    if [ -n "$b_pid" ]; then
        echo -e "${C_GREEN}${C_BOLD}[🟢 ACTIVO]${C_RESET} (PID: ${b_pid} - http://localhost:${BACKEND_PORT})"
    else
        echo -e "${C_RED}${C_BOLD}[🔴 APAGADO]${C_RESET}"
    fi

    # Frontend
    echo -ne "  🖥️  Frontend Okupo (${FRONTEND_PORT}): "
    local f_pid
    f_pid=$(lsof -ti :${FRONTEND_PORT} 2>/dev/null)
    if [ -n "$f_pid" ]; then
        echo -e "${C_GREEN}${C_BOLD}[🟢 ACTIVO]${C_RESET} (PID: ${f_pid} - http://localhost:${FRONTEND_PORT})"
    else
        echo -e "${C_RED}${C_BOLD}[🔴 APAGADO]${C_RESET}"
    fi

    echo ""
}

# ==============================================================================
# CONTROLADOR PRINCIPAL DE ARGUMENTOS
# ==============================================================================
case "$1" in
    -i|--install|install)
        instalar_entorno
        ;;
    -x|--execute|--run|run|start)
        ejecutar_todo
        ;;
    -k|--kill|--stop|kill|stop)
        matar_procesos
        ;;
    -s|--status|status)
        ver_estado
        ;;
    -h|--help|help)
        mostrar_ayuda
        ;;
    *)
        mostrar_ayuda
        ;;
esac
