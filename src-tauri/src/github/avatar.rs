//! Avatar del perfil: URL permitida, validación de la respuesta y data URL en base64.

const AVATAR_PREFIX: &str = "https://avatars.githubusercontent.com/";
pub(super) const MAX_AVATAR_BYTES: usize = 256 * 1024;
const IMAGE_TYPES: [&str; 4] = ["image/png", "image/jpeg", "image/gif", "image/webp"];

/// URL de la versión pequeña del avatar, solo si es del host de avatares de GitHub.
pub fn avatar_request_url(avatar_url: &str) -> Option<String> {
    if !avatar_url.starts_with(AVATAR_PREFIX) {
        return None;
    }
    let separator = if avatar_url.contains('?') { '&' } else { '?' };
    Some(format!("{avatar_url}{separator}s=96"))
}

/// `data:<tipo>;base64,…` de una respuesta 200 con imagen admitida y no vacía de hasta 256 KB.
pub fn to_data_url(status: u16, content_type: Option<&str>, bytes: &[u8]) -> Option<String> {
    let mime = content_type?.split(';').next()?.trim().to_ascii_lowercase();
    let accepted = status == 200
        && IMAGE_TYPES.contains(&mime.as_str())
        && (1..=MAX_AVATAR_BYTES).contains(&bytes.len());
    accepted.then(|| format!("data:{mime};base64,{}", base64(bytes)))
}

/// Base64 estándar (RFC 4648) con relleno; sin dependencias para tan poco código.
pub fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= chunk.len() {
                out.push(ALPHABET[(n >> (18 - 6 * i)) as usize & 63] as char);
            } else {
                out.push('=');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_con_los_vectores_de_la_rfc_4648() {
        let cases = [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ];
        for (input, expected) in cases {
            assert_eq!(base64(input.as_bytes()), expected, "{input}");
        }
    }

    #[test]
    fn base64_usa_mas_y_barra_en_los_dos_ultimos_simbolos() {
        assert_eq!(base64(&[0xfb, 0xff]), "+/8=");
    }

    #[test]
    fn la_url_del_avatar_pide_el_tamano_pequeno() {
        assert_eq!(
            avatar_request_url("https://avatars.githubusercontent.com/u/1?v=4").as_deref(),
            Some("https://avatars.githubusercontent.com/u/1?v=4&s=96")
        );
        assert_eq!(
            avatar_request_url("https://avatars.githubusercontent.com/u/1").as_deref(),
            Some("https://avatars.githubusercontent.com/u/1?s=96")
        );
    }

    #[test]
    fn solo_se_acepta_el_host_de_avatares_de_github() {
        for url in [
            "https://avatars.githubusercontent.com.evil.test/u/1",
            "http://avatars.githubusercontent.com/u/1",
            "https://evil.test/a.png",
            "https://evil.test/https://avatars.githubusercontent.com/",
        ] {
            assert_eq!(avatar_request_url(url), None, "{url}");
        }
    }

    #[test]
    fn los_tipos_de_imagen_admitidos_se_convierten_en_data_url() {
        for mime in ["image/png", "image/jpeg", "image/gif", "image/webp"] {
            assert_eq!(
                to_data_url(200, Some(mime), b"foo").as_deref(),
                Some(format!("data:{mime};base64,Zm9v").as_str())
            );
        }
    }

    #[test]
    fn el_tipo_se_normaliza_sin_parametros_ni_mayusculas() {
        assert_eq!(
            to_data_url(200, Some("IMAGE/PNG; charset=x"), b"foo").as_deref(),
            Some("data:image/png;base64,Zm9v")
        );
    }

    #[test]
    fn los_demas_tipos_o_estados_no_valen() {
        assert_eq!(to_data_url(200, Some("text/html"), b"foo"), None);
        assert_eq!(to_data_url(200, Some("image/svg+xml"), b"foo"), None);
        assert_eq!(to_data_url(200, None, b"foo"), None);
        assert_eq!(to_data_url(404, Some("image/png"), b"foo"), None);
        assert_eq!(to_data_url(200, Some("image/png"), b""), None);
    }

    #[test]
    fn el_tamano_maximo_es_256_kb() {
        let max = vec![0u8; 262_144];
        assert!(to_data_url(200, Some("image/png"), &max).is_some());
        let over = vec![0u8; 262_145];
        assert_eq!(to_data_url(200, Some("image/png"), &over), None);
    }
}
