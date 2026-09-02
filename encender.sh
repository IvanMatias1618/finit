#!/usr/bin/env bash

# ==============================================================================
#                  ⚡ FINITE BACKEND ENGINE - CONTROL SCRIPT ⚡
# ==============================================================================

# Colores y Estilos ANSI
C_RESET="\033[0m"
C_BOLD="\033[1m"
C_DIM="\033[2m"

# Colores de Texto
C_CYAN="\033[36m"
C_GREEN="\033[32m"
C_YELLOW="\033[33m"
C_RED="\033[31m"
C_MAGENTA="\033[35m"
C_WHITE="\033[97m"

# Fondos
BG_CYAN="\033[46m\033[30m"
BG_GREEN="\033[42m\033[30m"
BG_RED="\033[41m\033[97m"

# Rutas y Variables
DIR_FINITE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DIR_PG_DATA="${HOME}/.postgres/data"
PG_LOGFILE="${HOME}/.postgres/logfile"
FINITE_LOG="${DIR_FINITE}/finite.log"
FINITE_PID_FILE="${DIR_FINITE}/.finite.pid"
FINITE_BIN="${DIR_FINITE}/target/debug/Finite"
FINITE_PORT=3000

# Banner Principal
banner() {
    clear
    echo -e "${C_CYAN}${C_BOLD}"
    echo "  ███████╗██╗███╗   ██╗██╗████████╗███████╗"
    echo "  ██╔════╝██║████╗  ██║██║╚══██╔══╝██╔════╝"
    echo "  █████╗  ██║██╔██╗ ██║██║   ██║   █████╗  "
    echo "  ██╔══╝  ██║██║╚██╗██║██║   ██║   ██╔══╝  "
    echo "  ██║     ██║██║ ╚████║██║   ██║   ███████╗"
    echo "  ╚═╝     ╚═╝╚═╝  ╚═══╝╚═╝   ╚═╝   ╚══════╝"
    echo -e "       ${C_MAGENTA}🚀 Motor Backend en Rust / Axum${C_RESET}"
    echo -e "${C_DIM}  --------------------------------------------------${C_RESET}"
}

# Comprobar estado de PostgreSQL
check_postgres() {
    if pg_isready -h localhost -p 5432 >/dev/null 2>&1; then
        return 0 # Activo
    else
        return 1 # Inactivo
    fi
}

# Comprobar estado de Finite
check_finite() {
    # 1. Por PID File
    if [ -f "$FINITE_PID_FILE" ]; then
        local pid
        pid=$(cat "$FINITE_PID_FILE")
        if ps -p "$pid" > /dev/null 2>&1; then
            return 0
        fi
    fi

    # 2. Por Puerto 3000
    local port_pid
    port_pid=$(lsof -ti :${FINITE_PORT} 2>/dev/null)
    if [ -n "$port_pid" ]; then
        echo "$port_pid" > "$FINITE_PID_FILE"
        return 0
    fi

    return 1
}

# Encender PostgreSQL
start_postgres() {
    echo -e "\n${C_BOLD}${C_WHITE}📦 [1/2] Verificando PostgreSQL...${C_RESET}"
    if check_postgres; then
        echo -e "  ${C_GREEN}✔ PostgreSQL ya se encuentra en ejecución en localhost:5432${C_RESET}"
    else
        echo -e "  ${C_YELLOW}⚡ Iniciando servidor PostgreSQL (~/.postgres/data)...${C_RESET}"
        pg_ctl -D "$DIR_PG_DATA" -l "$PG_LOGFILE" start >/dev/null 2>&1
        sleep 1.5

        if check_postgres; then
            echo -e "  ${C_GREEN}✔ PostgreSQL iniciado correctamente.${C_RESET}"
        else
            echo -e "  ${C_RED}✖ Error: No se pudo iniciar PostgreSQL. Revisa ${PG_LOGFILE}${C_RESET}"
            return 1
        fi
    fi
    return 0
}

# Encender Finite Backend
start_finite() {
    banner
    echo -e "${C_BOLD}${C_WHITE}🚀 INICIANDO SERVICIOS DE FINITE${C_RESET}\n"

    # Iniciar base de datos primero
    if ! start_postgres; then
        echo -e "\n${C_RED}✖ Abortando inicio de Finite debido a fallo en la base de datos.${C_RESET}"
        return 1
    fi

    echo -e "\n${C_BOLD}${C_WHITE}⚙️  [2/2] Iniciando motor Finite (Rust/Axum)...${C_RESET}"
    if check_finite; then
        local pid
        pid=$(cat "$FINITE_PID_FILE")
        echo -e "  ${C_YELLOW}⚠ Finite ya está corriendo (PID: ${pid}) en http://localhost:${FINITE_PORT}${C_RESET}"
        return 0
    fi

    cd "$DIR_FINITE" || exit 1

    # Compilar primero si no existe el binario o para asegurar cambios
    echo -e "  ${C_CYAN}🔨 Compilando binario de Finite...${C_RESET}"
    cargo build >/dev/null 2>&1

    if [ ! -f "$FINITE_BIN" ]; then
        echo -e "  ${C_RED}✖ Error de compilación con cargo build.${C_RESET}"
        return 1
    fi

    echo -e "  ${C_CYAN}🚀 Lanzando servidor en segundo plano...${C_RESET}"
    nohup setsid "$FINITE_BIN" > "$FINITE_LOG" 2>&1 &
    local new_pid=$!
    echo "$new_pid" > "$FINITE_PID_FILE"

    echo -ne "  ${C_DIM}⏳ Verificando enlace en puerto ${FINITE_PORT}...${C_RESET}"
    local count=0
    local started=0
    while [ $count -lt 10 ]; do
        sleep 0.8
        if lsof -i :${FINITE_PORT} >/dev/null 2>&1 || grep -q "Server running on" "$FINITE_LOG" 2>/dev/null; then
            started=1
            break
        fi
        if ! ps -p "$new_pid" >/dev/null 2>&1; then
            break
        fi
        echo -ne "."
        count=$((count + 1))
    done
    echo ""

    if [ $started -eq 1 ]; then
        echo -e "\n${BG_GREEN}  ✔ FINITE ENCENDIDO EXITOSAMENTE  ${C_RESET}"
        echo -e "  ${C_BOLD}📍 Endpoint Local:${C_RESET} ${C_CYAN}http://localhost:${FINITE_PORT}${C_RESET}"
        echo -e "  ${C_BOLD}📄 Log en tiempo real:${C_RESET} ${C_DIM}${FINITE_LOG}${C_RESET}"
        echo -e "  ${C_BOLD}🔢 PID:${C_RESET} ${new_pid}"
    else
        echo -e "\n${BG_RED}  ✖ ERROR AL INICIAR FINITE  ${C_RESET}"
        echo -e "${C_YELLOW}Últimas líneas del registro:${C_RESET}"
        tail -n 12 "$FINITE_LOG" 2>/dev/null
        rm -f "$FINITE_PID_FILE"
    fi
}

# Apagar Finite
stop_finite() {
    banner
    echo -e "${C_BOLD}${C_WHITE}🛑 APAGANDO FINITE BACKEND${C_RESET}\n"

    local killed=0

    # Por PID File
    if [ -f "$FINITE_PID_FILE" ]; then
        local pid
        pid=$(cat "$FINITE_PID_FILE")
        if ps -p "$pid" > /dev/null 2>&1; then
            echo -e "  ${C_YELLOW}⚡ Deteniendo proceso Finite (PID: ${pid})...${C_RESET}"
            kill "$pid" 2>/dev/null
            sleep 1
            if ps -p "$pid" > /dev/null 2>&1; then
                kill -9 "$pid" 2>/dev/null
            fi
            killed=1
        fi
        rm -f "$FINITE_PID_FILE"
    fi

    # Por Puerto
    local port_pids
    port_pids=$(lsof -ti :${FINITE_PORT} 2>/dev/null)
    if [ -n "$port_pids" ]; then
        echo -e "  ${C_YELLOW}⚡ Liberando puerto :${FINITE_PORT}...${C_RESET}"
        for p in $port_pids; do
            kill -9 "$p" 2>/dev/null
        done
        killed=1
    fi

    # Limpiar procesos binarios huérfanos
    pkill -f "target/debug/Finite" >/dev/null 2>&1

    if [ $killed -eq 1 ]; then
        echo -e "\n${C_GREEN}✔ Finite ha sido apagado correctamente.${C_RESET}"
    else
        echo -e "\n${C_DIM}ℹ Finite no estaba en ejecución.${C_RESET}"
    fi
}

# Apagar Todo (Finite + PostgreSQL)
stop_all() {
    stop_finite
    echo -e "\n${C_BOLD}${C_WHITE}📦 Deteniendo PostgreSQL...${C_RESET}"
    if check_postgres; then
        pg_ctl -D "$DIR_PG_DATA" stop -m fast >/dev/null 2>&1
        sleep 1
        echo -e "  ${C_GREEN}✔ PostgreSQL apagado.${C_RESET}"
    else
        echo -e "  ${C_DIM}ℹ PostgreSQL ya estaba apagado.${C_RESET}"
    fi
    echo -e "\n${BG_RED}  🛑 TODOS LOS SERVICIOS APAGADOS  ${C_RESET}\n"
}

# Estado de Servicios
status() {
    banner
    echo -e "${C_BOLD}${C_WHITE}📊 ESTADO DEL ENTORNO DE FINITE${C_RESET}\n"

    # PostgreSQL
    echo -ne "  🐘 PostgreSQL Database:  "
    if check_postgres; then
        echo -e "${C_GREEN}${C_BOLD}[🟢 ACTIVO]${C_RESET} (localhost:5432)"
    else
        echo -e "${C_RED}${C_BOLD}[🔴 APAGADO]${C_RESET}"
    fi

    # Finite
    echo -ne "  ⚡ Finite Backend:       "
    if check_finite; then
        local pid
        pid=$(cat "$FINITE_PID_FILE" 2>/dev/null || lsof -ti :${FINITE_PORT} 2>/dev/null)
        echo -e "${C_GREEN}${C_BOLD}[🟢 ACTIVO]${C_RESET} (PID: ${pid} en http://localhost:${FINITE_PORT})"
    else
        echo -e "${C_RED}${C_BOLD}[🔴 APAGADO]${C_RESET}"
    fi

    echo -e "\n${C_DIM}--------------------------------------------------${C_RESET}"
    echo -e "  📁 Directorio: ${C_CYAN}${DIR_FINITE}${C_RESET}"
    echo -e "  📄 Log:        ${C_CYAN}${FINITE_LOG}${C_RESET}"
    echo -e "${C_DIM}--------------------------------------------------${C_RESET}\n"
}

# Reiniciar
restart() {
    stop_finite
    sleep 1
    start_finite
}

# Ver Logs en vivo
logs() {
    banner
    echo -e "${C_BOLD}${C_WHITE}📄 MOSTRANDO LOGS DE FINITE (Presiona Ctrl+C para salir)${C_RESET}\n"
    if [ -f "$FINITE_LOG" ]; then
        tail -f "$FINITE_LOG"
    else
        echo -e "${C_YELLOW}Aún no hay archivo de log generado.${C_RESET}"
    fi
}

# Menú Interactivo
menu() {
    while true; do
        banner
        status
        echo -e "${C_BOLD}${C_WHITE}¿Qué deseas hacer?${C_RESET}"
        echo -e "  ${C_GREEN}1)${C_RESET} 🚀 Encender Finite (+ PostgreSQL)"
        echo -e "  ${C_RED}2)${C_RESET} 🛑 Apagar Finite"
        echo -e "  ${C_YELLOW}3)${C_RESET} 🔄 Reiniciar Finite"
        echo -e "  ${C_CYAN}4)${C_RESET} 📄 Ver logs en vivo"
        echo -e "  ${C_MAGENTA}5)${C_RESET} 🛑 Apagar Todo (Finite + PostgreSQL)"
        echo -e "  ${C_WHITE}6)${C_RESET} 🚪 Salir"
        echo ""
        read -rp "Selecciona una opción [1-6]: " opt
        case $opt in
            1) start_finite; read -rp "Presiona Enter para continuar...";;
            2) stop_finite; read -rp "Presiona Enter para continuar...";;
            3) restart; read -rp "Presiona Enter para continuar...";;
            4) logs;;
            5) stop_all; read -rp "Presiona Enter para continuar...";;
            6) echo -e "\n${C_CYAN}¡Hasta luego! 👋${C_RESET}\n"; exit 0;;
            *) echo -e "${C_RED}Opción inválida.${C_RESET}"; sleep 1;;
        esac
    done
}

# Procesar Argumentos CLI
case "$1" in
    start|encender|on)
        start_finite
        ;;
    stop|apagar|off)
        stop_finite
        ;;
    stop-all|apagar-todo)
        stop_all
        ;;
    restart|reiniciar)
        restart
        ;;
    status|estado)
        status
        ;;
    logs)
        logs
        ;;
    *)
        menu
        ;;
esac
