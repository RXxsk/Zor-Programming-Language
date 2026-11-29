use eframe::egui;
use std::{fs, path::PathBuf};

const STARTER: &str = "# Mi primer programa en Zor\n\ndefinir mensaje = \"Hola desde Zor Studio\"\nmostrar mensaje\n";

struct ZorStudio {
    source: String,
    file_path: String,
    status: String,
    show_help: bool,
}

impl Default for ZorStudio {
    fn default() -> Self {
        Self {
            source: STARTER.to_owned(),
            file_path: "programa.zor".to_owned(),
            status: "Listo. Crea o abre un archivo .zor.".to_owned(),
            show_help: false,
        }
    }
}

impl ZorStudio {
    fn new_file(&mut self) {
        self.source = String::new();
        self.file_path = "programa.zor".to_owned();
        self.status = "Archivo nuevo.".to_owned();
    }

    fn open_file(&mut self) {
        let path = PathBuf::from(self.file_path.trim());
        match fs::read_to_string(&path) {
            Ok(contents) => {
                self.source = contents;
                self.status = format!("Abierto: {}", path.display());
            }
            Err(error) => self.status = format!("No se pudo abrir el archivo: {error}"),
        }
    }

    fn save_file(&mut self) {
        let path = PathBuf::from(self.file_path.trim());
        if path.as_os_str().is_empty() {
            self.status = "Escribe una ruta para guardar el archivo.".to_owned();
            return;
        }
        match fs::write(&path, &self.source) {
            Ok(()) => self.status = format!("Guardado: {}", path.display()),
            Err(error) => self.status = format!("No se pudo guardar: {error}"),
        }
    }

    fn validate_indentation(&mut self) {
        let issues = check_indentation(&self.source);
        self.status = if issues.is_empty() {
            "Revisión básica correcta: indentación en bloques de 4 espacios. Esto no sustituye al compilador de Zor.".to_owned()
        } else {
            issues.join("  •  ")
        };
    }
}

fn check_indentation(source: &str) -> Vec<String> {
    let mut issues = Vec::new();
    for (index, line) in source.lines().enumerate() {
        let leading = line.chars().take_while(|c| *c == ' ' || *c == '\t').collect::<String>();
        if leading.contains('\t') {
            issues.push(format!("Línea {}: usa espacios, no tabuladores.", index + 1));
        } else if leading.len() % 4 != 0 {
            issues.push(format!("Línea {}: la indentación debe avanzar en bloques de 4 espacios.", index + 1));
        }
    }
    issues
}

#[cfg(test)]
mod tests {
    use super::check_indentation;

    #[test]
    fn accepts_four_space_indentation() {
        assert!(check_indentation("definir x = 1\nsi x es 1\n    mostrar x\n").is_empty());
    }

    #[test]
    fn rejects_tabs() {
        assert!(check_indentation("\tmostrar x").iter().any(|issue| issue.contains("tabuladores")));
    }

    #[test]
    fn rejects_partial_indent_levels() {
        assert!(check_indentation("  mostrar x").iter().any(|issue| issue.contains("bloques de 4")));
    }
}

impl eframe::App for ZorStudio {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Adaptar la distribución al ancho real disponible sin cambiar las funciones del editor.
        let viewport_width = ctx.content_rect().width();
        let compact = viewport_width < 720.0;

        egui::TopBottomPanel::top("topbar").show(ctx, |ui| {
            ui.vertical(|ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.heading(
                        egui::RichText::new("Zor Studio")
                            .strong()
                            .color(egui::Color32::from_rgb(105, 180, 255)),
                    );
                    if !compact {
                        ui.label(egui::RichText::new("Entorno de desarrollo").small().color(egui::Color32::GRAY));
                    }
                });
                ui.separator();
                ui.horizontal_wrapped(|ui| {
                    if ui.button("＋ Nuevo").clicked() { self.new_file(); }
                    if ui.button("Abrir").clicked() { self.open_file(); }
                    if ui.button("Guardar").clicked() { self.save_file(); }
                    if ui.button("Revisar").on_hover_text("Revisar indentación de cuatro espacios").clicked() {
                        self.validate_indentation();
                    }
                    if ui.button("Ayuda").clicked() { self.show_help = !self.show_help; }
                });
            });
        });

        if compact {
            // En teléfonos el explorador pasa a un panel desplegable para no robar
            // el ancho del editor ni deformar el área de escritura.
            egui::TopBottomPanel::top("mobile_project").show(ctx, |ui| {
                egui::CollapsingHeader::new("Proyecto y herramientas")
                    .default_open(false)
                    .show(ui, |ui| {
                        ui.label(egui::RichText::new("PROYECTO").small().strong().color(egui::Color32::GRAY));
                        ui.label("📄 programa.zor");
                        ui.separator();
                        ui.label("ARCHIVO ACTIVO");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.file_path)
                                .hint_text("Ruta del archivo .zor")
                                .desired_width(ui.available_width()),
                        );
                        ui.horizontal_wrapped(|ui| {
                            if ui.button("Comprobar indentación").clicked() { self.validate_indentation(); }
                            if ui.button("Restaurar ejemplo").clicked() {
                                self.source = STARTER.to_owned();
                                self.status = "Ejemplo restaurado.".to_owned();
                            }
                        });
                        ui.label(
                            egui::RichText::new("Usa una ruta local accesible para abrir o guardar.")
                                .small()
                                .color(egui::Color32::GRAY),
                        );
                    });
            });
        } else {
            egui::SidePanel::left("project")
                .resizable(true)
                .default_width(220.0)
                .show(ctx, |ui| {
                    ui.heading("EXPLORADOR");
                    ui.label(egui::RichText::new("PROYECTO").small().strong().color(egui::Color32::GRAY));
                    ui.label("📄 programa.zor");
                    ui.separator();
                    ui.label("ARCHIVO ACTIVO");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.file_path)
                            .hint_text("Ruta del archivo .zor")
                            .desired_width(ui.available_width()),
                    );
                    ui.label(
                        egui::RichText::new("Usa una ruta local accesible para abrir o guardar.")
                            .small()
                            .color(egui::Color32::GRAY),
                    );
                    ui.separator();
                    ui.label("HERRAMIENTAS");
                    if ui.button("Comprobar indentación").clicked() { self.validate_indentation(); }
                    if ui.button("Restaurar ejemplo").clicked() {
                        self.source = STARTER.to_owned();
                        self.status = "Ejemplo restaurado.".to_owned();
                    }
                });
        }

        egui::TopBottomPanel::bottom("statusbar").show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(egui::RichText::new("●").color(egui::Color32::from_rgb(80, 190, 120)));
                ui.label(&self.status);
                ui.separator();
                ui.label(format!(
                    "{} líneas · {} caracteres",
                    self.source.lines().count(),
                    self.source.chars().count()
                ));
                if !compact {
                    ui.separator();
                    ui.label("Zor · Español latino");
                }
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading("programa.zor");
                ui.label(
                    egui::RichText::new("ZOR")
                        .small()
                        .strong()
                        .color(egui::Color32::from_rgb(105, 180, 255)),
                );
            });
            ui.separator();

            let editor_width = ui.available_width().max(120.0);
            egui::ScrollArea::both()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut self.source)
                            .font(egui::TextStyle::Monospace)
                            .desired_width(editor_width)
                            .desired_rows(if compact { 14 } else { 28 })
                            .lock_focus(true),
                    );
                });
        });

        if self.show_help {
            egui::Window::new("Ayuda de Zor Studio")
                .open(&mut self.show_help)
                .resizable(!compact)
                .default_width((viewport_width - 32.0).clamp(280.0, 560.0))
                .show(ctx, |ui| {
                    ui.heading("Editor de Zor");
                    ui.label("Escribe programas con extensión .zor. La indentación del lenguaje usa bloques de cuatro espacios.");
                    ui.monospace("definir mensaje = \"Hola mundo\"\nmostrar mensaje");
                    ui.separator();
                    ui.label("Esta primera versión permite crear, editar, abrir, guardar y revisar la indentación. La ejecución y compilación se conectarán cuando el compilador de Zor esté disponible.");
                });
        }
    }
}
#[cfg(not(target_os = "android"))]
fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions::default();
    eframe::run_native("Zor Studio", options, Box::new(|_cc| Ok(Box::new(ZorStudio::default()))))
}
