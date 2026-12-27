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
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = egui::Color32::BLACK; // AMOLED negro puro
        visuals.window_fill = egui::Color32::from_rgb(10, 10, 10);
        visuals.extreme_bg_color = egui::Color32::BLACK;
        visuals.code_bg_color = egui::Color32::from_rgb(10, 10, 10);
        visuals.faint_bg_color = egui::Color32::from_rgb(22, 22, 22);
        visuals.widgets.inactive.bg_fill = egui::Color32::from_rgb(22, 22, 22);
        visuals.widgets.hovered.bg_fill = egui::Color32::from_rgb(38, 38, 38);
        visuals.widgets.active.bg_fill = egui::Color32::WHITE;
        visuals.selection.bg_fill = egui::Color32::from_rgb(66, 66, 66);
        visuals.override_text_color = Some(egui::Color32::WHITE);
        visuals.widgets.inactive.fg_stroke.color = egui::Color32::from_rgb(189, 189, 189);
        visuals.widgets.hovered.fg_stroke.color = egui::Color32::WHITE;
        visuals.widgets.active.fg_stroke.color = egui::Color32::BLACK;
        visuals.widgets.inactive.bg_stroke.color = egui::Color32::from_rgb(46, 46, 46);
        visuals.widgets.hovered.bg_stroke.color = egui::Color32::from_rgb(97, 97, 97);
        visuals.selection.stroke.color = egui::Color32::WHITE;
        visuals.hyperlink_color = egui::Color32::WHITE;
        visuals.warn_fg_color = egui::Color32::WHITE;
        visuals.error_fg_color = egui::Color32::WHITE;
        ctx.set_visuals(visuals);

        let width = ctx.screen_rect().width();
        let compact = width < 760.0;
        let accent = egui::Color32::WHITE; // monocromático: sin acento de color
        let panel = egui::Color32::from_rgb(10, 10, 10);
        let muted = egui::Color32::from_rgb(158, 158, 158);

        egui::TopBottomPanel::top("topbar")
            .frame(egui::Frame::none().fill(panel).inner_margin(egui::Margin::symmetric(18.0, 12.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new("◈").size(25.0).strong().color(accent));
                    ui.vertical(|ui| {
                        ui.heading(egui::RichText::new("Zor Studio").strong().color(accent));
                        ui.label(egui::RichText::new("ENTORNO DE DESARROLLO").size(9.0).color(muted));
                    });
                    ui.add_space(18.0);
                    ui.separator();
                    ui.add_space(10.0);
                    let actions = [
                        ("＋ Nuevo", egui::Color32::from_rgb(22, 22, 22)),
                        ("Abrir", egui::Color32::from_rgb(22, 22, 22)),
                        ("Guardar", egui::Color32::WHITE),
                        ("Revisar", egui::Color32::from_rgb(22, 22, 22)),
                        ("Ayuda", egui::Color32::from_rgb(22, 22, 22)),
                    ];
                    for (index, (label, fill)) in actions.iter().enumerate() {
                        let text_color = if *fill == egui::Color32::WHITE { egui::Color32::BLACK } else { egui::Color32::WHITE };
                        let button = egui::Button::new(egui::RichText::new(*label).strong().color(text_color))
                            .fill(*fill)
                            .min_size(egui::vec2(if compact { 70.0 } else { 88.0 }, 34.0));
                        if ui.add(button).clicked() {
                            match index {
                                0 => self.new_file(),
                                1 => self.open_file(),
                                2 => self.save_file(),
                                3 => self.validate_indentation(),
                                4 => self.show_help = !self.show_help,
                                _ => {}
                            }
                        }
                    }
                });
            });

        egui::TopBottomPanel::bottom("statusbar")
            .frame(egui::Frame::none().fill(panel).inner_margin(egui::Margin::symmetric(16.0, 8.0)))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(egui::RichText::new("●").color(egui::Color32::WHITE));
                    ui.label(egui::RichText::new(&self.status).color(muted));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(format!(
                            "{} líneas  ·  {} caracteres",
                            self.source.lines().count(),
                            self.source.chars().count()
                        )).color(muted));
                    });
                });
            });

        if !compact {
            egui::SidePanel::left("project")
                .resizable(true)
                .default_width(238.0)
                .width_range(190.0..=320.0)
                .frame(egui::Frame::none().fill(panel).inner_margin(egui::Margin::same(16.0)))
                .show(ctx, |ui| {
                    ui.label(egui::RichText::new("ESPACIO DE TRABAJO").size(10.0).strong().color(muted));
                    ui.add_space(12.0);
                    ui.heading("Proyecto");
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("▸  Zor Studio").color(accent).strong());
                    ui.add_space(6.0);
                    ui.label("   ◈  programa.zor");
                    ui.add_space(18.0);
                    ui.separator();
                    ui.add_space(12.0);
                    ui.label(egui::RichText::new("ARCHIVO ACTIVO").size(10.0).strong().color(muted));
                    ui.add_space(6.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut self.file_path)
                            .hint_text("Ruta del archivo .zor")
                            .desired_width(ui.available_width()),
                    );
                    ui.add_space(12.0);
                    ui.label(egui::RichText::new("HERRAMIENTAS").size(10.0).strong().color(muted));
                    ui.add_space(6.0);
                    if ui.add_sized([ui.available_width(), 34.0], egui::Button::new("⌕  Comprobar indentación")).clicked() {
                        self.validate_indentation();
                    }
                    if ui.add_sized([ui.available_width(), 34.0], egui::Button::new("↺  Restaurar ejemplo")).clicked() {
                        self.source = STARTER.to_owned();
                        self.status = "Ejemplo restaurado.".to_owned();
                    }
                    ui.add_space(14.0);
                    ui.separator();
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new("Zor · Español latino").small().color(muted));
                });
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(egui::Color32::BLACK).inner_margin(egui::Margin::same(18.0)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.heading(if compact { "programa.zor" } else { "Editor" });
                    ui.add_space(8.0);
                    ui.label(egui::RichText::new("ZOR").small().strong().color(accent));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new("● Guardado local").small().color(muted));
                    });
                });
                ui.add_space(10.0);
                egui::Frame::none()
                    .fill(egui::Color32::from_rgb(10, 10, 10))
                    .rounding(egui::Rounding::same(12.0))
                    .inner_margin(egui::Margin::same(14.0))
                    .show(ui, |ui| {
                        let editor_height = ui.available_height().max(240.0);
                        ui.add_sized(
                            [ui.available_width(), editor_height],
                            egui::TextEdit::multiline(&mut self.source)
                                .font(egui::TextStyle::Monospace)
                                .desired_rows(if compact { 24 } else { 42 })
                                .lock_focus(true),
                        );
                    });
            });

        if self.show_help {
            egui::Window::new("Ayuda de Zor Studio")
                .open(&mut self.show_help)
                .resizable(!compact)
                .default_width((width - 32.0).clamp(280.0, 560.0))
                .show(ctx, |ui| {
                    ui.heading("Editor de Zor");
                    ui.label("Crea y edita archivos .zor. Usa cuatro espacios para cada nivel de indentación.");
                    ui.monospace("definir mensaje = \"Hola mundo\"\nmostrar mensaje");
                    ui.separator();
                    ui.label("Abrir, guardar y revisar indentación están disponibles. La compilación y ejecución se habilitarán cuando se integre el compilador real de Zor.");
                });
        }
    }
}

#[cfg(not(target_os = "android"))]
fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions::default();
    eframe::run_native("Zor Studio", options, Box::new(|_cc| Ok(Box::new(ZorStudio::default()))))
}
