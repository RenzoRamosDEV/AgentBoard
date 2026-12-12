//! Modelos que corren en local (Ollama, LM Studio, GGUF): gratuitos por definición.
//!
//! Criterio de codeburn (MIT, © 2026 AgentSeal, `looksLikeLocalModel`).

/// Etiqueta `nombre:tag` (Ollama, LM Studio) o huella de cuantización/GGUF al final, salvo los
/// nombres de Bedrock (`…-v1:0`, `arn:aws:bedrock:…`), que son de pago.
pub fn looks_like_local_model(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    if has_bedrock_version(&name) || name.starts_with("arn:aws:bedrock:") {
        return false;
    }
    (name.contains(':') && !name.starts_with("http")) || has_quantization_suffix(&name)
}

fn is_digits(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())
}

fn is_alphanumeric(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// `-<mayor>:<menor>` o `-v<mayor>:<menor>` al final, con ambos números.
fn has_bedrock_version(name: &str) -> bool {
    let Some((head, minor)) = name.rsplit_once(':') else {
        return false;
    };
    let before_major = head.trim_end_matches(|c: char| c.is_ascii_digit());
    let has_major = before_major.len() < head.len();
    let before_major = before_major.strip_suffix('v').unwrap_or(before_major);
    is_digits(minor) && has_major && before_major.ends_with('-')
}

const QUANTIZATION_MARKS: [&str; 5] = ["bf16", "fp16", "gguf", "f16", "f32"];

/// `-`/`_` seguido de `bf16`, `fp16`, `gguf`, `f16`, `f32` o `q2`…`q8` (con variantes `_k_m`).
/// A diferencia de codeburn, que solo admite un segmento `_x` tras el nivel, aquí caben varios:
/// si no, la cuantización más común de GGUF (`q4_k_m`) no se reconocería.
fn has_quantization_suffix(name: &str) -> bool {
    name.match_indices(['-', '_'])
        .any(|(i, _)| is_quantization(&name[i + 1..]))
}

fn is_quantization(tail: &str) -> bool {
    if QUANTIZATION_MARKS.contains(&tail) {
        return true;
    }
    let Some(rest) = tail.strip_prefix('q') else {
        return false;
    };
    let Some(variant) = rest.strip_prefix(|c: char| ('2'..='8').contains(&c)) else {
        return false;
    };
    variant.is_empty()
        || variant
            .strip_prefix('_')
            .is_some_and(|v| v.split('_').all(is_alphanumeric))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_cases(cases: &[(&str, bool)]) {
        for (name, expected) in cases {
            assert_eq!(looks_like_local_model(name), *expected, "{name}");
        }
    }

    #[test]
    fn etiqueta_de_ollama_o_lm_studio_es_local() {
        assert_cases(&[
            ("llama3.1:8b", true),
            ("qwen3.6:35b-a3b-bf16", true),
            ("llama3:8", true),
            ("x-v1:", true),
            ("x-v:0", true),
            ("x-1:0b", true),
        ]);
    }

    #[test]
    fn version_de_bedrock_no_es_local() {
        assert_cases(&[
            ("anthropic.claude-haiku-4-5-20251001-v1:0", false),
            ("openai.gpt-oss-120b-1:0", false),
            ("x-v12:34", false),
        ]);
    }

    #[test]
    fn arn_de_bedrock_no_es_local() {
        assert_cases(&[
            (
                "arn:aws:bedrock:us-east-1:123456789012:inference-profile",
                false,
            ),
            ("ARN:AWS:Bedrock:eu-west-1:1:x", false),
            ("arn:aws:s3:x", true),
        ]);
    }

    #[test]
    fn url_no_es_etiqueta_local() {
        assert_cases(&[
            ("http://localhost:11434/x", false),
            ("https://h:1/x", false),
        ]);
    }

    #[test]
    fn huellas_de_cuantizacion_son_locales() {
        assert_cases(&[
            ("mistral-7b-instruct-q4_k_m", true),
            ("phi-3-gguf", true),
            ("x-q8", true),
            ("x-q2", true),
            ("x_q5_0", true),
            ("x_f16", true),
            ("x-f32", true),
            ("x-bf16", true),
            ("x_fp16", true),
            ("PHI-3-GGUF", true),
            ("X-Q4_K_M", true),
        ]);
    }

    #[test]
    fn nivel_de_cuantizacion_fuera_de_q2_a_q8_no_es_local() {
        assert_cases(&[("x-q9", false), ("x-q1", false), ("x-q10", false)]);
    }

    #[test]
    fn huella_sin_separador_o_no_final_no_es_local() {
        assert_cases(&[
            ("xq4", false),
            ("xgguf", false),
            ("x.f16", false),
            ("x-gguf-v2", false),
            ("x-q4_", false),
            ("x-q4__k", false),
            ("x-q4_k-m", false),
            ("x-q4k", false),
            ("x-f8", false),
        ]);
    }

    #[test]
    fn modelos_de_pago_sin_huellas_no_son_locales() {
        assert_cases(&[
            ("claude-opus-5-5", false),
            ("gpt-6-astra", false),
            ("", false),
        ]);
    }
}
