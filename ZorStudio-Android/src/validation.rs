pub(super) fn check_indentation(source: &str) -> Vec<String> {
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
