//! Rutas de proyecto que los agentes escriben con distinta grafía (`c:\x`, `C:/x/`).

fn has_drive(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
}

fn is_windows(path: &str) -> bool {
    has_drive(path) || path.contains('\\')
}

/// Grafía única de una ruta de Windows: separadores `\`, unidad en mayúscula y sin separador final.
/// Las rutas POSIX se devuelven tal cual.
pub fn normalize(path: &str) -> String {
    if !is_windows(path) {
        return path.to_string();
    }
    let mut out = path.replace('/', "\\");
    if has_drive(&out) {
        out[..1].make_ascii_uppercase();
    }
    let min_len = if has_drive(&out) { 3 } else { 1 };
    while out.len() > min_len && out.ends_with('\\') {
        out.pop();
    }
    out
}

/// Identidad de una ruta: en Windows las mayúsculas no distinguen carpetas.
pub fn key(path: &str) -> String {
    if is_windows(path) {
        normalize(path).to_lowercase()
    } else {
        path.to_string()
    }
}

/// ¿Tienen `a` y `b` la misma `key`? Sin reservar memoria salvo con rutas de Windows, para
/// las comparaciones en bucle.
pub fn same_key(a: &str, b: &str) -> bool {
    if is_windows(a) || is_windows(b) {
        key(a) == key(b)
    } else {
        a == b
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_key_equivale_a_comparar_las_claves() {
        let paths = [
            "/home/renzo/repo",
            "/home/renzo/Repo",
            "/home/renzo/repo/",
            r"C:\Users\renzo\Repo",
            r"c:\users\renzo\repo\",
            "C:/Users/renzo/Repo",
            r"\\servidor\comun",
            "",
        ];
        for a in paths {
            for b in paths {
                assert_eq!(same_key(a, b), key(a) == key(b), "{a:?} {b:?}");
            }
        }
    }

    #[test]
    fn normaliza_rutas_de_windows() {
        for (raw, expected) in [
            (r"C:\Users\renzo\Repo", r"C:\Users\renzo\Repo"),
            (r"c:\Users\renzo\Repo", r"C:\Users\renzo\Repo"),
            ("C:/Users/renzo", r"C:\Users\renzo"),
            (r"C:\Users/renzo\Repo", r"C:\Users\renzo\Repo"),
            (r"C:\Users\renzo\", r"C:\Users\renzo"),
            ("c:/Users/renzo//", r"C:\Users\renzo"),
            (r"C:\", r"C:\"),
            ("c:/", r"C:\"),
            ("c:", "C:"),
            (r"\\server\share\dir\", r"\\server\share\dir"),
            (r"\\server\share", r"\\server\share"),
            (r"repo\sub\", r"repo\sub"),
            ("\\", "\\"),
        ] {
            assert_eq!(normalize(raw), expected, "{raw}");
        }
    }

    #[test]
    fn las_rutas_posix_no_se_tocan() {
        for raw in [
            "/home/u/Repo",
            "/home/u/Repo/",
            "/",
            "",
            "1:/x",
            "ab:/x",
            "C",
        ] {
            assert_eq!(normalize(raw), raw, "{raw}");
            assert_eq!(key(raw), raw, "{raw}");
        }
    }

    #[test]
    fn la_clave_de_windows_ignora_grafia_y_mayusculas() {
        let same = [
            r"C:\Users\Renzo\Repo",
            "c:/users/renzo/repo/",
            r"C:\USERS\renzo/Repo\\",
        ];
        for raw in same {
            assert_eq!(key(raw), key(same[0]), "{raw}");
        }
        assert_eq!(key(r"C:\Música"), key("c:/MÚSICA"));
        assert_eq!(key(r"\\Server\Share\"), key(r"\\server\share"));
        assert_ne!(key(r"C:\Users\renzo"), key(r"C:\Users\renz"));
        assert_ne!(key(r"C:\Users\renzo"), key(r"D:\Users\renzo"));
    }

    #[test]
    fn la_clave_posix_distingue_mayusculas() {
        assert_ne!(key("/home/U/repo"), key("/home/u/repo"));
    }
}
