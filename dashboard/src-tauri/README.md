# MesaFood Cocina para Windows

La versión de escritorio usa WebView2 y una integración nativa con la cola de impresión de Windows. En modo escritorio, descubre las impresoras instaladas y envía los tickets ESC/POS como trabajos RAW a Windows; no se conecta a QZ Tray. La versión web sigue usando QZ Tray.

## Requisitos para compilar

- Windows 10/11 x64.
- Rust estable con el target MSVC.
- Visual Studio Build Tools con MSVC y Windows SDK.
- Microsoft Edge WebView2 Runtime.
- Variables `VITE_SUPABASE_URL` y `VITE_SUPABASE_KEY` para compilar el dashboard.
- Controlador de Windows instalado para cada impresora térmica.

## Desarrollo y empaquetado

Desde `dashboard`:

```powershell
npm install
npm run desktop:dev
npm run desktop:build
```

El instalador NSIS queda bajo `dashboard/src-tauri/target/release/bundle/nsis`.

## Instalación en la PC del restaurante

La PC destino no necesita Node.js, Rust ni Visual Studio. Esos son requisitos únicamente para generar el instalador. En la PC destino:

1. Instalá el controlador de Windows de cada impresora y conectalas por USB. Confirmá que Windows cree dos impresoras/colas distintas.
2. Ejecutá el instalador MesaFood y abrí la aplicación. No hace falta instalar ni abrir QZ Tray para imprimir desde esta versión de escritorio.
3. Iniciá sesión con el usuario de cocina. En los selectores asigná una cola a **Comanda** y la otra a **Cuentas**. La aplicación bloquea asignar la misma cola a ambas funciones y muestra el puerto que Windows detectó.
4. Usá **Probar comanda** y **Probar cuenta** antes de operar. Si se reinstala en otra PC, volvé a asignar los roles: los puertos y nombres de impresora son propios de cada instalación de Windows.

Los teléfonos de los mozos pueden seguir usando la aplicación web. La PC de cocina necesita Internet para sincronizar pedidos y cada teléfono necesita conectividad para comunicarse con el backend. El envío físico a las dos impresoras USB se hace localmente desde la PC de cocina.

La aplicación de escritorio sigue necesitando internet para sincronizar pedidos con Supabase. Las impresoras USB deben aparecer instaladas en Windows; este puente quita QZ Tray, pero no instala controladores ni puede imprimir si la cola o el hardware de Windows están pausados/desconectados.
