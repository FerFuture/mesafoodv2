#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(not(windows))]
compile_error!("MesaFood desktop printing currently targets Windows.");

#[cfg(windows)]
mod winspool {
    use std::ffi::c_void;
    use std::io;
    use std::ptr;
    use std::slice;
    use std::str;

    type Handle = *mut c_void;
    type Bool = i32;

    #[repr(C)]
    struct PrinterInfo2W {
        server_name: *mut u16,
        printer_name: *mut u16,
        share_name: *mut u16,
        port_name: *mut u16,
        driver_name: *mut u16,
        comment: *mut u16,
        location: *mut u16,
        dev_mode: *mut c_void,
        separator_file: *mut u16,
        print_processor: *mut u16,
        data_type: *mut u16,
        parameters: *mut u16,
        security_descriptor: *mut c_void,
        attributes: u32,
        priority: u32,
        default_priority: u32,
        start_time: u32,
        until_time: u32,
        status: u32,
        jobs: u32,
        average_ppm: u32,
    }

    #[repr(C)]
    struct DocInfo1W {
        doc_name: *mut u16,
        output_file: *mut u16,
        data_type: *mut u16,
    }

    #[link(name = "winspool")]
    unsafe extern "system" {
        fn EnumPrintersW(
            flags: u32,
            name: *const u16,
            level: u32,
            buffer: *mut u8,
            buffer_size: u32,
            needed: *mut u32,
            returned: *mut u32,
        ) -> Bool;
        fn GetDefaultPrinterW(name: *mut u16, needed: *mut u32) -> Bool;
        fn OpenPrinterW(name: *mut u16, printer: *mut Handle, defaults: *mut c_void) -> Bool;
        fn ClosePrinter(printer: Handle) -> Bool;
        fn StartDocPrinterW(printer: Handle, level: u32, doc_info: *mut u8) -> u32;
        fn EndDocPrinter(printer: Handle) -> Bool;
        fn StartPagePrinter(printer: Handle) -> Bool;
        fn EndPagePrinter(printer: Handle) -> Bool;
        fn WritePrinter(printer: Handle, buffer: *const c_void, size: u32, written: *mut u32) -> Bool;
    }

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn utf16_ptr(value: *const u16) -> String {
        if value.is_null() {
            return String::new();
        }
        unsafe {
            let mut length = 0usize;
            while *value.add(length) != 0 {
                length += 1;
            }
            String::from_utf16_lossy(slice::from_raw_parts(value, length))
        }
    }

    pub fn list_printers() -> Result<Vec<(String, String, String, bool)>, String> {
        let mut needed = 0u32;
        let mut returned = 0u32;
        unsafe {
            EnumPrintersW(0x00000002 | 0x00000004, ptr::null(), 2, ptr::null_mut(), 0, &mut needed, &mut returned);
            if needed == 0 {
                return Ok(Vec::new());
            }
            let mut buffer = vec![0u64; (needed as usize + 7) / 8];
            let ok = EnumPrintersW(
                0x00000002 | 0x00000004,
                ptr::null(),
                2,
                buffer.as_mut_ptr() as *mut u8,
                (buffer.len() * 8) as u32,
                &mut needed,
                &mut returned,
            );
            if ok == 0 {
                return Err(io::Error::last_os_error().to_string());
            }
            let entries = buffer.as_ptr() as *const PrinterInfo2W;
            let mut printers = Vec::with_capacity(returned as usize);
            let mut default_needed = 0u32;
            GetDefaultPrinterW(ptr::null_mut(), &mut default_needed);
            let mut default_buffer = vec![0u16; default_needed as usize];
            let default_name = if default_needed > 0
                && GetDefaultPrinterW(default_buffer.as_mut_ptr(), &mut default_needed) != 0
            {
                utf16_ptr(default_buffer.as_ptr())
            } else {
                String::new()
            };
            for index in 0..returned as usize {
                let entry = &*entries.add(index);
                let printer_name = utf16_ptr(entry.printer_name);
                if !printer_name.is_empty() {
                    let is_default = printer_name.eq_ignore_ascii_case(&default_name);
                    printers.push((
                        printer_name,
                        utf16_ptr(entry.port_name),
                        utf16_ptr(entry.driver_name),
                        is_default,
                    ));
                }
            }
            Ok(printers)
        }
    }

    pub fn print_raw(printer_name: &str, bytes: &[u8], job_name: &str) -> Result<(), String> {
        let mut name = wide(printer_name);
        let mut document = wide(job_name);
        let mut raw_type = wide("RAW");
        let doc_info = DocInfo1W {
            doc_name: document.as_mut_ptr(),
            output_file: ptr::null_mut(),
            data_type: raw_type.as_mut_ptr(),
        };
        let mut printer: Handle = ptr::null_mut();
        unsafe {
            if OpenPrinterW(name.as_mut_ptr(), &mut printer, ptr::null_mut()) == 0 {
                return Err(format!("No se pudo abrir la impresora: {}", io::Error::last_os_error()));
            }
            let result = (|| {
                if StartDocPrinterW(printer, 1, &doc_info as *const DocInfo1W as *mut u8) == 0 {
                    return Err(format!("Windows no pudo iniciar el trabajo: {}", io::Error::last_os_error()));
                }
                if StartPagePrinter(printer) == 0 {
                    EndDocPrinter(printer);
                    return Err(format!("Windows no pudo abrir la página: {}", io::Error::last_os_error()));
                }
                let mut offset = 0usize;
                while offset < bytes.len() {
                    let chunk_size = (bytes.len() - offset).min(u32::MAX as usize) as u32;
                    let mut written = 0u32;
                    let ok = WritePrinter(
                        printer,
                        bytes[offset..].as_ptr() as *const c_void,
                        chunk_size,
                        &mut written,
                    );
                    if ok == 0 || written == 0 {
                        EndPagePrinter(printer);
                        EndDocPrinter(printer);
                        return Err(format!("Windows no pudo enviar datos: {}", io::Error::last_os_error()));
                    }
                    offset += written as usize;
                }
                if EndPagePrinter(printer) == 0 || EndDocPrinter(printer) == 0 {
                    return Err(format!("Windows no pudo cerrar el trabajo: {}", io::Error::last_os_error()));
                }
                Ok(())
            })();
            ClosePrinter(printer);
            result
        }
    }
}

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct Printer {
    name: String,
    connection: String,
    driver: String,
    is_default: bool,
}

#[tauri::command]
fn list_printers() -> Result<Vec<Printer>, String> {
    winspool::list_printers().map(|printers| {
        printers.into_iter().map(|(name, connection, driver, is_default)| Printer {
            name,
            connection,
            driver,
            is_default,
        }).collect()
    })
}

#[tauri::command]
fn print_raw(printer: String, data_hex: String, job_name: Option<String>) -> Result<String, String> {
    if printer.trim().is_empty() {
        return Err("Elegí una impresora.".to_string());
    }
    let cleaned = data_hex.trim();
    if cleaned.is_empty() || cleaned.len() % 2 != 0 || cleaned.len() > 2_000_000 {
        return Err("El trabajo de impresión tiene un formato inválido.".to_string());
    }
    let bytes = (0..cleaned.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&cleaned[index..index + 2], 16)
            .map_err(|_| "El trabajo de impresión contiene datos inválidos.".to_string()))
        .collect::<Result<Vec<_>, _>>()?;
    winspool::print_raw(&printer, &bytes, job_name.as_deref().unwrap_or("MesaFood"))?;
    Ok(printer)
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![list_printers, print_raw])
        .run(tauri::generate_context!())
        .expect("No se pudo iniciar MesaFood Cocina");
}

