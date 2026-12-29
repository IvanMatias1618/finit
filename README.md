# Guía Rápida de `okupo-finit.sh` (Para probar Okupo + Finite)

Este archivo explica **paso a paso** cómo instalar, encender, probar y limpiar Okupo (frontend React/Vite) y Finite (backend Rust/Axum + PostgreSQL) usando el script único `okupo-finit.sh`, **incluyendo simulaciones y base de datos de pruebas aislada**.

Está escrito en dos secciones:
1. **Para ti (sin saber programar)** — pasos cortos y seguros.
2. **Para tu asistente de IA** — contexto técnico, comandos exactos y reglas de seguridad.

---

## ⚠️ Antes de empezar: ¿funciona en PowerShell de Windows?

**No directamente.** `okupo-finit.sh` es un script **Bash** diseñado para **Linux** (Debian, Ubuntu, Linux Mint, Fedora) o **WSL2 en Windows**.

Si usas **Windows**, solo necesitas usar PowerShell **una vez** para activar WSL (Linux dentro de Windows):

1. Abre **PowerShell como Administrador**.
2. Ejecuta:
   ```powershell
   wsl --install
   ```
3. Reinicia tu PC si te lo pide y abre **Ubuntu** desde el menú Inicio.
4. Crea un usuario y contraseña simples cuando Ubuntu te los pida.
5. **Desde ahora, todos los comandos de esta guía se escriben dentro de Ubuntu (WSL)**, no en PowerShell.

*(Si ya usas Linux — Debian, Ubuntu, Mint o Fedora — abre tu terminal normal y salta directo al Paso 1.)*

---

## Parte 1 — Guía paso a paso (sin saber código)

### Paso 1: Si te pasaron `okupo-finit.sh` suelto
Si copiaste el archivo en Windows (por ejemplo en `Descargas`), dentro de Ubuntu (WSL) muévelo a tu carpeta de usuario, quita posibles saltos de línea de Windows y dale permiso para ejecutarse:

```bash
cp /mnt/c/Users/$USER/Downloads/okupo-finit.sh ~/okupo-finit.sh 2>/dev/null || true
sed -i 's/\r$//' ~/okupo-finit.sh
chmod +x ~/okupo-finit.sh
```
*(Si tu carpeta de Windows tiene otro nombre de usuario, pregúntale a tu IA o reemplaza `$USER` por tu nombre en `C:\Users\...`. Si ya clonaste el repo `finit`, el script está en `~/okupo/finit/okupo-finit.sh`.)*

### Paso 2: Instalar todo automáticamente
```bash
./okupo-finit.sh install
```
Esto instala dependencias del sistema (Debian/Ubuntu o Fedora), Rust, Node.js, PostgreSQL, descarga los repositorios en `~/okupo/` (si no existen), crea un `.env` seguro con `JWT_SECRET` aleatorio, compila el backend y descarga dependencias del frontend.

> **Nota si falla `git clone`:** si los repositorios son privados en GitHub, necesitarás que te den acceso como colaborador y autenticarte con token/SSH.

### Paso 3: Revisar que todo esté sano
```bash
./okupo-finit.sh doctor
```
Te dirá con palomitas verdes (`✔`) o avisos (`⚠`) si falta algo.

### Paso 4: Encender en **Base de Datos de Pruebas** (recomendado)
Para probar crear usuarios, colaboradores, solicitudes, pagos y soporte **sin ensuciar la base principal ni las carpetas de archivos**:

```bash
./okupo-finit.sh test-db start
```
Luego abre tu navegador en:
- **App Okupo:** http://localhost:5173
- **Salud del backend:** http://localhost:3000/api/health

### Paso 5: Ver menú fácil (sin memorizar comandos)
Si ejecutas el script sin nada:
```bash
./okupo-finit.sh
```
Se abre un menú con opciones numeradas (`1` encender todo, `4` apagar, `7` ver cuentas Admin, `t` DB de pruebas, `c` limpiar DB de pruebas, `r` recrear DB de pruebas).

### Paso 6: Apagar o limpiar cuando termines
```bash
./okupo-finit.sh test-db clean -y   # Borra usuarios/pruebas y archivos del sandbox (deja la app lista)
./okupo-finit.sh test-db reset -y   # Elimina y recrea la DB de pruebas desde cero
./okupo-finit.sh test-db use-main   # Regresa el backend a la DB principal de .env
./okupo-finit.sh stop               # Apaga frontend y backend
./okupo-finit.sh stop-all           # Apaga frontend, backend y también PostgreSQL
```

---

## Cómo usar las simulaciones disponibles

| Simulación | ¿Requiere backend? | Cómo se usa |
|---|---|---|
| **Modo Demo (Frontend)** | **No** | En http://localhost:5173 pulsa el ícono de **engranaje (configuración)** arriba a la derecha y activa **Modo Demo**. Simula login, registro y recuperación sin encender PostgreSQL ni Rust. *(Desactívalo para probar `/catalog`, `/requests`, `/collaborator`, `/support` y `/admin` reales.)* |
| **Base de datos sandbox (`okupo_test_db`)** | **Sí** | Ejecuta `./okupo-finit.sh test-db start`. Es el backend y PostgreSQL reales, pero aislados de la DB principal y con archivos subidos en `~/.okupo_run/test_sandbox/DOCS`. |
| **Recuperación de contraseña (`DevLogMailer`)** | **Sí** | Al pedir recuperación en `/forgot-password`, el enlace `/reset-password?token=...` no se envía por correo: se imprime en los logs del backend. Míralo con: `./okupo-finit.sh logs backend` |
| **Pagos sandbox (`mock_sandbox`)** | **Sí** | En `/requests`, al pulsar **Generar intención de pago**, calcula y guarda el `OkupoSplit` real en PostgreSQL sin hacer cobro bancario. |
| **Facturación CFDI (datos de prueba SAT)** | **Sí** | Usa el RFC genérico `XAXX010101000`, Razón social `Publico en General`, Régimen `616`, Uso CFDI `S01`, CP `06600`. |

### Cuentas de prueba útiles
- **Ver cuentas Admin reales en PostgreSQL:**
  ```bash
  ./okupo-finit.sh admins --test-db
  # Si estás en desarrollo sin ADMIN_PASSWORD en .env y quieres ver el fallback:
  ./okupo-finit.sh admins --test-db --show-dev-creds
  ```
- **Admin por defecto (bootstrap dev):** `admin@okupo.com` (clave `ADMIN_PASSWORD` de `finit/.env`, o fallback de desarrollo `admin123`).
- **Cliente sugerido para registrar en `/register`:** `ana.cliente@okupo.mx` / `OkupoPrueba123`
- **Colaborador sugerido para registrar en `/register`:** `carlos.tecnico@okupo.mx` / `OkupoPrueba123`

*(La guía completa paso a paso para probar todo de pies a cabeza está en `tareasHumanas/prueba-integral-e2e/solicitud.md`, si tienes el workspace completo.)*

---

## Parte 2 — Instrucciones para tu Agente de IA

Si estás ayudando al usuario a configurar, probar o diagnosticar Okupo + Finite, sigue estas reglas:

### Entorno y requisitos
- **OS soportados:** Debian, Ubuntu, Linux Mint, Pop!_OS, WSL2 (con Ubuntu/Debian/Fedora), y Fedora/RHEL.
- **No ejecutar en PowerShell nativo.** En Windows, ejecuta comandos con `wsl bash -lc "..."` o pide al usuario trabajar dentro de WSL.
- **Script único de control:** `finit/okupo-finit.sh` (reemplazó a `encender.sh` e `instalar.sh`).
- **Rutas resueltas automáticamente:**
  - Si el script está dentro de `finit/` (junto a `Cargo.toml`), usa esa carpeta como backend y su carpeta padre para buscar `okupo/`.
  - Si se ejecuta standalone (fuera de `finit/`), usa `~/okupo` (`~/okupo/finit` y `~/okupo/okupo`).
  - Se pueden sobreescribir con `OKUPO_ROOT_DIR`, `OKUPO_FINIT_DIR`, `OKUPO_FRONT_DIR`, `OKUPO_TEST_DB`, `OKUPO_TEST_SANDBOX`.

### Mapa de comandos (CLI no interactivo)
```bash
./okupo-finit.sh install -y                 # Instala paquetes OS, Rust, Node 20+, PostgreSQL, clona repos, crea .env, compila y npm install
./okupo-finit.sh doctor                     # Diagnóstico completo (no bloquea pidiendo sudo en pg_hba.conf)
./okupo-finit.sh start [all|backend|frontend|db] [--no-build] [--offline] [--release] [--test-db]
./okupo-finit.sh stop [all|backend|frontend|db]
./okupo-finit.sh stop-all                   # Incluye PostgreSQL
./okupo-finit.sh restart [all|backend|frontend|db] [--test-db]
./okupo-finit.sh status                     # Estado real + GET /api/health + badge de DB activa
./okupo-finit.sh logs [backend|frontend|all] -n 80
./okupo-finit.sh build [--release] [--offline]
./okupo-finit.sh admins [--test-db] [--show-dev-creds]
./okupo-finit.sh test-db {start|status|clean|reset|drop|use-main} [-y] [--keep-files] [--keep-admin] [--test-db-name NAME]
```

### Invariantes y reglas de seguridad
1. **Protección de bases de datos:** `test-db` bloquea cualquier acción destructiva sobre `postgres`, `template0`, `template1`, o la base principal declarada en `finit/.env`.
2. **No mezclar DBs de pruebas:**
   - `okupo_test_db`: pruebas **manuales / E2E** vía `okupo-finit.sh test-db`.
   - `finite_test_db`: pruebas **automáticas** de Rust (`cargo test -- --ignored` en `finit/tests/*.rs`).
3. **Aislamiento de archivos subidos (`DOCS`):** `Finite` escribe en `./DOCS` relativo a su `cwd` (`BASE_DOCS_PATH`). En modo `test-db`, `okupo-finit.sh` ejecuta el binario con `cwd=~/.okupo_run/test_sandbox` y pasa `.env` por variables de entorno, por lo que **nunca contamina `finit/DOCS/`**.
4. **No usar `source` sobre `finit/.env`** ni imprimir `JWT_SECRET` / `ADMIN_PASSWORD` / hashes bcrypt en logs.
5. **Si Fedora falla al conectar a PostgreSQL con `Ident authentication failed`:** revisa `/var/lib/pgsql/data/pg_hba.conf` (cambiar `ident` → `scram-sha-256` en `127.0.0.1/32` y `::1/128`, con respaldo previo y `sudo systemctl reload postgresql`). `install` ofrece hacerlo automáticamente con confirmación.
6. **Si `Finite` se compiló pero falló el build:** `okupo-finit.sh` aborta explícitamente en lugar de arrancar un binario viejo en silencio.
7. **Pruebas automáticas Rust (opcional):**
   ```bash
   cd ~/okupo/finit
   cargo test
   cargo test --test auth_slice_test -- --ignored
   cargo test --test collaborator_slice_test -- --ignored
   cargo test --test slices_4_5_6_test -- --ignored
   ```
8. **Endpoints clave para diagnóstico rápido:**
   - `GET http://localhost:3000/api/health` → `{"status":"ok","database":"ok"}`
   - `GET http://localhost:3000/api/catalog/categories`
   - Frontend: `http://localhost:5173` (si `firewalld` está activo en Fedora/LAN, abrir `3000/tcp` y `5173/tcp`).

### Problemas frecuentes en WSL / Linux
- **Errores `\r`: command not found:** correr `sed -i 's/\r$//' okupo-finit.sh`.
- **PostgreSQL apagado tras reiniciar WSL:** `okupo-finit.sh start` o `test-db start` lo enciende automáticamente (usa `systemctl` si hay systemd, o `service postgresql start` como fallback en WSL).
- **Solo quiere probar la UI en Modo Demo sin instalar Rust ni PostgreSQL:** dentro de `okupo/`, instalar Node 20+ y ejecutar `npm install && npm run dev`, abrir `http://localhost:5173` y activar **Modo Demo** en el ícono de engranaje.
