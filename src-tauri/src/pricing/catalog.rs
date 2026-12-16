//! Catálogo de precios de modelos en formato LiteLLM.

use super::aliases::{BUILTIN_ALIASES, ROUTER_PREFIXES};
use anyhow::{Context, Result};
use serde_json::{Map, Value};
use std::collections::HashMap;
use std::sync::OnceLock;

pub(crate) const SNAPSHOT_JSON: &str = include_str!("../../data/litellm-snapshot.json");
pub(crate) const FALLBACK_JSON: &str = include_str!("../../data/pricing-fallback.json");
const META_JSON: &str = include_str!("../../data/pricing-snapshot.meta.json");

/// `[entrada, salida, lectura caché, escritura 5 min, escritura 1 h]` en USD por millón.
pub type Rates = [f64; 5];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    Litellm,
    Snapshot,
    Manual,
    ModelsDev,
}

impl Origin {
    pub fn as_str(self) -> &'static str {
        match self {
            Origin::Litellm => "litellm",
            Origin::Snapshot => "snapshot",
            Origin::Manual => "manual",
            Origin::ModelsDev => "modelsdev",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub rates: Rates,
    /// Umbral de tokens de prompt y tarifas a partir de él.
    pub tier: Option<(u64, Rates)>,
    pub origin: Origin,
}

impl Entry {
    pub(crate) fn priced(&self) -> bool {
        self.rates[0] > 0.0 || self.rates[1] > 0.0
    }
}

/// Fabricantes cuya fila gana a la de un revendedor en el índice sin prefijo.
const MAKERS: [&str; 11] = [
    "anthropic",
    "openai",
    "gemini",
    "google",
    "xai",
    "deepseek",
    "mistral",
    "moonshot",
    "zai",
    "qwen",
    "meta",
];

#[derive(Debug, Default, Clone)]
pub struct Catalog {
    entries: HashMap<String, Entry>,
    /// Nombre tras la última `/`, en minúsculas → clave elegida.
    by_bare_name: HashMap<String, String>,
    /// Clave en minúsculas → clave, solo de entradas con precio.
    by_lowercase: HashMap<String, String>,
    /// Claves sin `/` y nombres del índice, de más largo a más corto.
    prefix_names: Vec<String>,
}

const PREFIX_SEPARATORS: [char; 3] = ['-', ':', '@'];
const VARIANT_SUFFIXES: [&str; 3] = [":thinking", ":cloud", "-tee"];

fn strip_prefix_ignore_case<'a>(name: &'a str, prefix: &str) -> Option<&'a str> {
    let head = name.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix)
        .then(|| &name[prefix.len()..])
}

fn strip_router_prefix(name: &str) -> Option<&str> {
    ROUTER_PREFIXES
        .iter()
        .find_map(|prefix| strip_prefix_ignore_case(name, prefix))
}

fn strip_variant_suffix(name: &str) -> Option<&str> {
    VARIANT_SUFFIXES.iter().find_map(|suffix| {
        let cut = name.len().checked_sub(suffix.len())?;
        name.get(cut..)?
            .eq_ignore_ascii_case(suffix)
            .then(|| &name[..cut])
    })
}

/// `5`, `10`, `4-…` o `4.5`: el resto empieza por otra versión del modelo, no por una variante.
fn starts_with_version(rest: &str) -> bool {
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    (1..=2).contains(&digits) && matches!(rest.as_bytes().get(digits), None | Some(b'-' | b'.'))
}

/// Prioridad de una fila del catálogo (menor es mejor): fabricante (prefijo de fabricante o clave
/// sin prefijo), entrada manual, revendedor y models.dev.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Precedence {
    Maker,
    Manual,
    Reseller,
    ModelsDev,
}

fn precedence(key: &str, entry: &Entry) -> Precedence {
    match entry.origin {
        Origin::Manual => Precedence::Manual,
        Origin::ModelsDev => Precedence::ModelsDev,
        Origin::Litellm | Origin::Snapshot => match key.split_once('/') {
            Some((provider, _)) if !MAKERS.contains(&provider.to_ascii_lowercase().as_str()) => {
                Precedence::Reseller
            }
            _ => Precedence::Maker,
        },
    }
}

/// Menor es mejor: con precio y de más prioridad.
fn rank(key: &str, entry: &Entry) -> (bool, Precedence) {
    (!entry.priced(), precedence(key, entry))
}

/// La de mejor rango de dos filas candidatas; ante empate, la primera.
fn better<'a>(
    first: Option<(&'a str, &'a Entry)>,
    second: Option<(&'a str, &'a Entry)>,
) -> Option<(&'a str, &'a Entry)> {
    match (first, second) {
        (Some(a), Some(b)) if rank(b.0, b.1) < rank(a.0, a.1) => Some(b),
        (a, b) => a.or(b),
    }
}

impl Catalog {
    fn new(entries: HashMap<String, Entry>) -> Self {
        let mut by_bare_name: HashMap<String, String> = HashMap::new();
        for (key, entry) in &entries {
            let Some((_, bare)) = key.rsplit_once('/') else {
                continue;
            };
            by_bare_name
                .entry(bare.to_ascii_lowercase())
                .and_modify(|best| {
                    if (rank(key, entry), key.as_str())
                        < (rank(best, &entries[best.as_str()]), best.as_str())
                    {
                        best.clone_from(key);
                    }
                })
                .or_insert_with(|| key.clone());
        }
        let mut by_lowercase: HashMap<String, String> = HashMap::new();
        for (key, _) in entries.iter().filter(|(_, e)| e.priced()) {
            by_lowercase
                .entry(key.to_ascii_lowercase())
                .and_modify(|best| {
                    if key < best {
                        best.clone_from(key);
                    }
                })
                .or_insert_with(|| key.clone());
        }
        let mut prefix_names: Vec<String> = entries
            .keys()
            .filter(|k| !k.contains('/'))
            .chain(by_bare_name.keys())
            .cloned()
            .collect();
        prefix_names.sort_by(|a, b| b.len().cmp(&a.len()).then_with(|| a.cmp(b)));
        prefix_names.dedup();
        Self {
            entries,
            by_bare_name,
            by_lowercase,
            prefix_names,
        }
    }

    /// Snapshot de LiteLLM ∪ relleno embebidos en el binario.
    pub fn embedded() -> &'static Catalog {
        static EMBEDDED: OnceLock<Catalog> = OnceLock::new();
        EMBEDDED.get_or_init(|| {
            let snapshot = parse_litellm(SNAPSHOT_JSON, Origin::Snapshot)
                .expect("el snapshot embebido es un objeto JSON (lo garantiza el test los_json_empaquetados_se_cargan)");
            let fallback = parse_litellm(FALLBACK_JSON, Origin::Manual)
                .expect("el relleno embebido es un objeto JSON (lo garantiza el test los_json_empaquetados_se_cargan)");
            snapshot.merge_missing(&fallback)
        })
    }

    /// Este catálogo completado con las entradas de `other` que le faltan.
    pub fn merge_missing(self, other: &Catalog) -> Catalog {
        let mut entries = self.entries;
        for (key, entry) in &other.entries {
            entries.entry(key.clone()).or_insert_with(|| entry.clone());
        }
        Catalog::new(entries)
    }

    /// Precio de un modelo guardado: pasos 1-7 de la cascada y, sin acierto, los mismos sin sufijo
    /// de variante (paso 8).
    pub fn resolve(&self, model: &str) -> Option<&Entry> {
        self.resolve_once(model)
            .or_else(|| self.resolve_once(strip_variant_suffix(model)?))
    }

    fn resolve_once(&self, model: &str) -> Option<&Entry> {
        let unrouted = strip_router_prefix(model);
        self.by_alias(model)
            .or_else(|| self.by_name_or_canonical(model))
            .or_else(|| self.by_name_or_canonical(unrouted?))
            .or_else(|| self.by_longest_prefix(canonical_name(unrouted.unwrap_or(model))))
            .or_else(|| self.by_lowercase(model))
    }

    fn by_alias(&self, model: &str) -> Option<&Entry> {
        let lowercase = model.to_ascii_lowercase();
        let (_, target) = BUILTIN_ALIASES
            .iter()
            .find(|(alias, _)| *alias == model || *alias == lowercase)?;
        self.by_name(target)
    }

    fn by_name(&self, name: &str) -> Option<&Entry> {
        self.keyed_by_name(name).map(|(_, entry)| entry)
    }

    /// La clave exacta o, si la fila del índice tiene más prioridad, la del índice.
    fn keyed_by_name(&self, name: &str) -> Option<(&str, &Entry)> {
        better(self.keyed(name), self.indexed(name))
    }

    fn keyed(&self, key: &str) -> Option<(&str, &Entry)> {
        self.entries
            .get_key_value(key)
            .map(|(key, entry)| (key.as_str(), entry))
    }

    fn by_name_or_canonical(&self, name: &str) -> Option<&Entry> {
        better(
            self.keyed_by_name(name),
            self.keyed_by_name(canonical_name(name)),
        )
        .map(|(_, entry)| entry)
    }

    fn by_longest_prefix(&self, name: &str) -> Option<&Entry> {
        for candidate in &self.prefix_names {
            let Some(rest) = name.strip_prefix(candidate.as_str()) else {
                continue;
            };
            let rest = match rest.strip_prefix(PREFIX_SEPARATORS) {
                Some(rest) => rest,
                None if rest.is_empty() => rest,
                None => continue,
            };
            if starts_with_version(rest) {
                return None;
            }
            match self.by_name(candidate) {
                Some(entry) if entry.priced() => return Some(entry),
                _ => continue,
            }
        }
        None
    }

    fn by_lowercase(&self, model: &str) -> Option<&Entry> {
        let key = self.by_lowercase.get(&model.to_ascii_lowercase())?;
        self.entries.get(key)
    }

    fn indexed(&self, name: &str) -> Option<(&str, &Entry)> {
        self.keyed(self.by_bare_name.get(&name.to_ascii_lowercase())?)
    }

    pub fn keys(&self) -> impl Iterator<Item = &String> {
        self.entries.keys()
    }

    pub fn get(&self, key: &str) -> Option<&Entry> {
        self.entries.get(key)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Un precio por token negativo, no finito o mayor que 1 USD es un dato corrupto.
fn valid_price(per_token: f64) -> Option<f64> {
    (per_token.is_finite() && (0.0..=1.0).contains(&per_token)).then_some(per_token)
}

/// Campos de precio leídos, en el orden de `Published`.
const PRICE_FIELDS: [&str; 4] = [
    "input_cost_per_token",
    "output_cost_per_token",
    "cache_read_input_token_cost",
    "cache_creation_input_token_cost",
];

/// Precios por token publicados: entrada, salida, lectura y escritura de caché.
type Published = [Option<f64>; 4];

const CACHE_READ_FACTOR: f64 = 0.1;
const CLAUDE_CACHE_WRITE_FACTOR: f64 = 1.25;
const ONE_HOUR_WRITE_FACTOR: f64 = 1.6;

fn price_field(fields: &Value, name: &str) -> Option<f64> {
    fields.get(name)?.as_f64().and_then(valid_price)
}

/// Nombre sin prefijo de proveedor, sin `@…`, sin `[…]` final ni sufijo de fecha `-AAAAMMDD`.
pub(crate) fn canonical_name(name: &str) -> &str {
    let mut m = name.rsplit('/').next().unwrap_or(name);
    if let Some(pos) = m.find('@') {
        m = &m[..pos];
    }
    if m.ends_with(']') {
        if let Some(pos) = m.rfind('[') {
            m = &m[..pos];
        }
    }
    match m.rsplit_once('-') {
        Some((head, date)) if date.len() == 8 && date.bytes().all(|b| b.is_ascii_digit()) => head,
        _ => m,
    }
}

fn derive_rates(published: Published, claude: bool) -> Rates {
    let per_million = |p: Option<f64>| p.map(|v| v * 1e6);
    let input = per_million(published[0]).unwrap_or(0.0);
    let output = per_million(published[1]).unwrap_or(0.0);
    let read = per_million(published[2]).unwrap_or(input * CACHE_READ_FACTOR);
    // Fuera de Claude (OpenAI, Gemini…) la escritura en caché no se cobra salvo que se publique.
    let write = per_million(published[3]).unwrap_or(if claude {
        input * CLAUDE_CACHE_WRITE_FACTOR
    } else {
        0.0
    });
    [input, output, read, write, write * ONE_HOUR_WRITE_FACTOR]
}

/// `(campo, n)` de una clave `<campo>_above_<n>k_tokens`.
fn tier_key(key: &str) -> Option<(usize, u64)> {
    PRICE_FIELDS.iter().enumerate().find_map(|(i, field)| {
        let n = key
            .strip_prefix(field)?
            .strip_prefix("_above_")?
            .strip_suffix("k_tokens")?;
        if !n.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        Some((i, n.parse().ok()?))
    })
}

/// Umbral (el menor) y precios publicados del tramo; entrada y salida ausentes toman la base y
/// la caché ausente se deriva de la entrada del tramo.
fn published_tier(fields: &Map<String, Value>, base: Published) -> Option<(u64, Published)> {
    let tiers: Vec<(usize, u64, f64)> = fields
        .iter()
        .filter_map(|(key, value)| {
            let (field, n) = tier_key(key)?;
            Some((field, n, value.as_f64().and_then(valid_price)?))
        })
        .collect();
    let threshold = tiers.iter().map(|(_, n, _)| *n).min()?;
    let mut published = [base[0], base[1], None, None];
    for (field, _, price) in tiers.iter().filter(|(_, n, _)| *n == threshold) {
        published[*field] = Some(*price);
    }
    Some((threshold.saturating_mul(1000), published))
}

/// Origen de una entrada del relleno según su campo `agentboard_source`.
fn fallback_origin(fields: &Value) -> Origin {
    match fields.get("agentboard_source").and_then(Value::as_str) {
        Some("modelsdev") => Origin::ModelsDev,
        _ => Origin::Manual,
    }
}

fn parse_entry(key: &str, fields: &Value, origin: Origin) -> Option<Entry> {
    let origin = match origin {
        Origin::Manual => fallback_origin(fields),
        other => other,
    };
    let base: Published = PRICE_FIELDS.map(|name| price_field(fields, name));
    if base[0].is_none() && base[1].is_none() {
        return None;
    }
    let name = canonical_name(key).to_ascii_lowercase();
    let claude = name.starts_with("claude-");
    let tiered = claude || name.starts_with("gpt-");
    let tier = fields
        .as_object()
        .filter(|_| tiered)
        .and_then(|fields| published_tier(fields, base))
        .map(|(threshold, published)| (threshold, derive_rates(published, claude)));
    Some(Entry {
        rates: derive_rates(base, claude),
        tier,
        origin,
    })
}

pub fn parse_litellm(json: &str, origin: Origin) -> Result<Catalog> {
    let root: Map<String, Value> =
        serde_json::from_str(json).context("el catálogo no es un objeto JSON")?;
    Ok(from_litellm_map(root, origin))
}

/// Como `parse_litellm`, sobre el objeto JSON ya leído.
pub(crate) fn from_litellm_map(root: Map<String, Value>, origin: Origin) -> Catalog {
    let entries = root
        .into_iter()
        .filter(|(key, _)| key != "sample_spec")
        .filter_map(|(key, fields)| {
            let entry = parse_entry(&key, &fields, origin)?;
            Some((key, entry))
        })
        .collect();
    Catalog::new(entries)
}

/// `generatedAt` (ISO 8601) de los metadatos en epoch ms.
fn parse_generated_at(meta: &str) -> Option<i64> {
    let meta: Value = serde_json::from_str(meta).ok()?;
    let iso = meta.get("generatedAt")?.as_str()?;
    Some(
        chrono::DateTime::parse_from_rfc3339(iso)
            .ok()?
            .timestamp_millis(),
    )
}

/// Fecha de generación del catálogo embebido (epoch ms).
pub fn embedded_generated_at() -> i64 {
    parse_generated_at(META_JSON).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(json: &str) -> Catalog {
        parse_litellm(json, Origin::Litellm).unwrap()
    }

    #[test]
    fn convierte_usd_por_token_a_usd_por_millon() {
        let c = parse(r#"{"m": {"input_cost_per_token": 3e-6, "output_cost_per_token": 1.5e-5}}"#);
        let e = c.get("m").unwrap();
        assert_eq!((e.rates[0], e.rates[1]), (3.0, 15.0));
        assert_eq!(e.origin, Origin::Litellm);
    }

    #[test]
    fn ignora_campos_ajenos_y_la_clave_de_ejemplo() {
        let con_extras = parse(
            r#"{"m": {"input_cost_per_token": 1e-6, "output_cost_per_token": 2e-6,
                      "max_tokens": 8192, "mode": "chat", "supports_vision": true},
                "sample_spec": {"input_cost_per_token": 1e-6, "output_cost_per_token": 2e-6}}"#,
        );
        let sin_extras =
            parse(r#"{"m": {"input_cost_per_token": 1e-6, "output_cost_per_token": 2e-6}}"#);
        assert_eq!(con_extras.get("m"), sin_extras.get("m"));
        assert!(con_extras.get("sample_spec").is_none());
        assert_eq!(con_extras.len(), 1);
    }

    #[test]
    fn sanea_precios_por_token() {
        for (raw, expected) in [
            (-1e-9, None),
            (f64::NAN, None),
            (f64::INFINITY, None),
            (f64::NEG_INFINITY, None),
            (0.0, Some(0.0)),
            (1.0, Some(1.0)),
            (1.000_000_1, None),
            (2e-6, Some(2e-6)),
        ] {
            assert_eq!(valid_price(raw), expected, "{raw}");
        }
    }

    fn entry(fields: &str) -> Option<Entry> {
        parse(&format!(r#"{{"m": {{{fields}}}}}"#))
            .get("m")
            .cloned()
    }

    #[test]
    fn precio_no_numerico_cuenta_como_ausente() {
        for bad in [r#""NaN""#, r#""x""#, "true", "null", "{}", "[1]"] {
            let e = entry(&format!(
                r#""input_cost_per_token": {bad}, "output_cost_per_token": 2e-6"#
            ))
            .unwrap_or_else(|| panic!("{bad}: la salida válida conserva la entrada"));
            assert_eq!((e.rates[0], e.rates[1]), (0.0, 2.0), "{bad}");
        }
    }

    #[test]
    fn limite_de_un_usd_por_token() {
        let uno = entry(r#""input_cost_per_token": 1, "output_cost_per_token": 2e-6"#).unwrap();
        assert_eq!(uno.rates[0], 1_000_000.0);
        let mas =
            entry(r#""input_cost_per_token": 1.0000001, "output_cost_per_token": 2e-6"#).unwrap();
        assert_eq!(mas.rates[0], 0.0);
    }

    #[test]
    fn precio_cero_es_valido() {
        let e = entry(r#""input_cost_per_token": 0, "output_cost_per_token": 0"#).unwrap();
        assert_eq!((e.rates[0], e.rates[1]), (0.0, 0.0));
    }

    #[test]
    fn solo_entrada_valida_deja_la_salida_a_cero() {
        let e = entry(r#""input_cost_per_token": 3e-6"#).unwrap();
        assert_eq!((e.rates[0], e.rates[1]), (3.0, 0.0));
    }

    #[test]
    fn entrada_sin_precio_valido_se_descarta() {
        assert!(entry(r#""mode": "chat""#).is_none());
        assert!(entry(r#""cache_read_input_token_cost": 1e-7"#).is_none());
    }

    #[test]
    fn precio_corrupto_no_impide_cargar_el_resto() {
        let c = parse(
            r#"{"roto": {"input_cost_per_token": -1, "output_cost_per_token": "NaN"},
                "bueno": {"input_cost_per_token": 1e-6, "output_cost_per_token": 2e-6}}"#,
        );
        assert!(c.get("roto").is_none());
        assert_eq!(c.get("bueno").unwrap().rates[1], 2.0);
        assert_eq!(c.len(), 1);
    }

    fn assert_rates(actual: Rates, expected: Rates) {
        for (a, e) in actual.iter().zip(expected) {
            assert!((a - e).abs() < 1e-9, "{actual:?} != {expected:?}");
        }
    }

    fn keyed(key: &str, fields: &str) -> Entry {
        parse(&format!(r#"{{"{key}": {{{fields}}}}}"#))
            .get(key)
            .cloned()
            .unwrap()
    }

    #[test]
    fn claude_sin_precios_de_escritura_deriva_1_25_y_1_6() {
        let e = keyed(
            "claude-sonnet-4-5",
            r#""input_cost_per_token": 3e-6, "output_cost_per_token": 1.5e-5,
               "cache_read_input_token_cost": 3e-7"#,
        );
        assert_rates(e.rates, [3.0, 15.0, 0.3, 3.75, 6.0]);
    }

    #[test]
    fn modelo_no_claude_sin_precio_de_escritura_no_cobra_la_escritura() {
        for key in ["gpt-x", "openai/o3", "gemini/gemini-2.5-pro", "deepseek-v3"] {
            let e = keyed(
                key,
                r#""input_cost_per_token": 2e-6, "output_cost_per_token": 8e-6"#,
            );
            assert_rates(e.rates, [2.0, 8.0, 0.2, 0.0, 0.0]);
        }
    }

    #[test]
    fn modelo_no_claude_con_precio_de_escritura_lo_respeta() {
        let e = keyed(
            "gpt-6",
            r#""input_cost_per_token": 2e-6, "output_cost_per_token": 8e-6,
               "cache_creation_input_token_cost": 2.5e-6"#,
        );
        assert_rates(e.rates, [2.0, 8.0, 0.2, 2.5, 4.0]);
    }

    #[test]
    fn modelo_no_claude_con_escritura_publicada_a_cero() {
        let e = keyed(
            "gpt-6",
            r#""input_cost_per_token": 2e-6, "output_cost_per_token": 8e-6,
               "cache_creation_input_token_cost": 0"#,
        );
        assert_rates(e.rates, [2.0, 8.0, 0.2, 0.0, 0.0]);
    }

    #[test]
    fn escritura_publicada_se_respeta() {
        let e = keyed(
            "claude-x",
            r#""input_cost_per_token": 3e-6, "output_cost_per_token": 1.5e-5,
               "cache_creation_input_token_cost": 5e-6"#,
        );
        assert_rates(e.rates, [3.0, 15.0, 0.3, 5.0, 8.0]);
    }

    #[test]
    fn la_clase_claude_se_decide_por_el_nombre_sin_prefijo() {
        let e = keyed(
            "anthropic/Claude-X@001",
            r#""input_cost_per_token": 4e-6, "output_cost_per_token": 1e-5"#,
        );
        assert_rates(e.rates, [4.0, 10.0, 0.4, 5.0, 8.0]);
    }

    #[test]
    fn fila_de_litellm_con_tramo() {
        let e = keyed(
            "anthropic/claude-sonnet-4-5",
            r#""input_cost_per_token": 3e-6, "output_cost_per_token": 1.5e-5,
               "cache_read_input_token_cost": 3e-7,
               "input_cost_per_token_above_200k_tokens": 6e-6,
               "output_cost_per_token_above_200k_tokens": 2.25e-5"#,
        );
        assert_rates(e.rates, [3.0, 15.0, 0.3, 3.75, 6.0]);
        let (threshold, tier) = e.tier.unwrap();
        assert_eq!(threshold, 200_000);
        assert_rates(tier, [6.0, 22.5, 0.6, 7.5, 12.0]);
    }

    #[test]
    fn tramo_con_cache_publicada() {
        let e = keyed(
            "claude-x",
            r#""input_cost_per_token": 3e-6, "output_cost_per_token": 1.5e-5,
               "input_cost_per_token_above_200k_tokens": 6e-6,
               "cache_read_input_token_cost_above_200k_tokens": 5e-7,
               "cache_creation_input_token_cost_above_200k_tokens": 9e-6"#,
        );
        assert_rates(e.tier.unwrap().1, [6.0, 15.0, 0.5, 9.0, 14.4]);
    }

    #[test]
    fn con_varios_umbrales_gana_el_menor() {
        let e = keyed(
            "gpt-5.4",
            r#""input_cost_per_token": 2.5e-6, "output_cost_per_token": 1.5e-5,
               "input_cost_per_token_above_272k_tokens": 5e-6,
               "output_cost_per_token_above_128k_tokens": 3e-5"#,
        );
        let (threshold, tier) = e.tier.unwrap();
        assert_eq!(threshold, 128_000);
        assert_rates(tier, [2.5, 30.0, 0.25, 0.0, 0.0]);
    }

    #[test]
    fn solo_claude_y_gpt_tienen_tramo() {
        let e = keyed(
            "gemini-x",
            r#""input_cost_per_token": 1e-6, "output_cost_per_token": 2e-6,
               "input_cost_per_token_above_200k_tokens": 2e-6"#,
        );
        assert_eq!(e.tier, None);
    }

    #[test]
    fn claves_de_tramo_corruptas_o_ajenas_no_crean_tramo() {
        let e = keyed(
            "gpt-x",
            r#""input_cost_per_token": 1e-6, "output_cost_per_token": 2e-6,
               "input_cost_per_token_above_200k_tokens": -1,
               "input_cost_per_token_above_xk_tokens": 2e-6,
               "input_cost_per_token_priority_above_100k_tokens": 2e-6"#,
        );
        assert_eq!(e.tier, None);
    }

    const PRICED: &str = r#"{"input_cost_per_token": 1e-6, "output_cost_per_token": 2e-6}"#;
    const PRICED_2: &str = r#"{"input_cost_per_token": 3e-6, "output_cost_per_token": 4e-6}"#;
    const FREE: &str = r#"{"input_cost_per_token": 0, "output_cost_per_token": 0}"#;

    fn indexed_input(json: &str, name: &str) -> Option<f64> {
        parse(json).indexed(name).map(|(_, e)| e.rates[0])
    }

    #[test]
    fn fabricante_frente_a_revendedor() {
        let json = format!(r#"{{"bedrock/claude-x": {PRICED}, "anthropic/claude-x": {PRICED_2}}}"#);
        assert_eq!(indexed_input(&json, "claude-x"), Some(3.0));
    }

    #[test]
    fn precio_cero_pierde_aunque_sea_del_fabricante() {
        let json = format!(r#"{{"openai/m": {FREE}, "azure/m": {PRICED}}}"#);
        assert_eq!(indexed_input(&json, "m"), Some(1.0));
    }

    const MUSE_META: &str = r#"{"input_cost_per_token": 1.25e-6, "output_cost_per_token": 4.25e-6,
        "cache_read_input_token_cost": 1.5e-7}"#;
    const MUSE_KYMA: &str =
        r#"{"input_cost_per_token": 1.688e-6, "output_cost_per_token": 5.738e-6}"#;
    const MUSE_VERTEX: &str =
        r#"{"input_cost_per_token": 1.3e-6, "output_cost_per_token": 4.3e-6}"#;

    fn resolved_rates(json: &str, model: &str) -> [f64; 3] {
        let e = parse(json).resolve(model).unwrap().clone();
        [e.rates[0], e.rates[1], e.rates[2]]
    }

    #[test]
    fn meta_es_fabricante_y_gana_a_los_revendedores_de_muse() {
        let json = format!(
            r#"{{"kyma/muse-spark-1.3": {MUSE_KYMA}, "meta/muse-spark-1.3": {MUSE_META},
                "vertex_ai/meta/muse-spark-1.3": {MUSE_VERTEX}}}"#
        );
        let r = resolved_rates(&json, "muse-spark-1.3");
        assert_rates([r[0], r[1], r[2], 0.0, 0.0], [1.25, 4.25, 0.15, 0.0, 0.0]);
    }

    #[test]
    fn meta_gana_a_vertex_ai_con_meta_en_medio() {
        let json = format!(
            r#"{{"meta/muse-wonder-1.0": {MUSE_META}, "vertex_ai/meta/muse-wonder-1.0": {MUSE_VERTEX}}}"#
        );
        assert_eq!(indexed_input(&json, "muse-wonder-1.0"), Some(1.25));
    }

    #[test]
    fn meta_llama_no_es_meta_y_sigue_siendo_revendedor() {
        let json = format!(r#"{{"meta-llama/llama-x": {PRICED_2}, "azure/llama-x": {PRICED}}}"#);
        assert_eq!(indexed_input(&json, "llama-x"), Some(1.0));
    }

    #[test]
    fn desempate_lexicografico_entre_revendedores() {
        let json = format!(r#"{{"bedrock/m": {PRICED_2}, "azure/m": {PRICED}}}"#);
        assert_eq!(indexed_input(&json, "m"), Some(1.0));
    }

    #[test]
    fn el_indice_usa_el_texto_tras_la_ultima_barra_en_minusculas() {
        let json = format!(r#"{{"openrouter/OpenAI/GPT-X": {PRICED}}}"#);
        assert_eq!(indexed_input(&json, "gpt-x"), Some(1.0));
        assert_eq!(indexed_input(&json, "openai/gpt-x"), None);
    }

    #[test]
    fn las_claves_sin_barra_no_entran_en_el_indice() {
        let json = format!(r#"{{"solo": {PRICED}}}"#);
        assert_eq!(indexed_input(&json, "solo"), None);
    }

    /// Catálogo con precio de entrada distinto por clave: `(clave, entrada en USD/millón)`.
    fn catalog(keys: &[(&str, f64)]) -> Catalog {
        let body: Vec<String> = keys
            .iter()
            .map(|(k, input)| {
                format!(
                    r#""{k}": {{"input_cost_per_token": {}, "output_cost_per_token": {}}}"#,
                    input / 1e6,
                    input / 1e6
                )
            })
            .collect();
        parse(&format!("{{{}}}", body.join(",")))
    }

    fn resolved(keys: &[(&str, f64)], model: &str) -> Option<f64> {
        catalog(keys).resolve(model).map(|e| e.rates[0])
    }

    #[test]
    fn resuelve_por_alias_incorporado() {
        assert_eq!(
            resolved(&[("claude-haiku-4-5", 1.0)], "claude-haiku-4.5"),
            Some(1.0)
        );
        assert_eq!(
            resolved(&[("anthropic/claude-haiku-4-5", 1.0)], "claude-haiku-4.5"),
            Some(1.0),
            "el destino del alias también se busca sin prefijo"
        );
    }

    #[test]
    fn el_alias_gana_a_la_clave_exacta() {
        let keys = [("cursor-auto", 9.0), ("claude-sonnet-4-5", 3.0)];
        assert_eq!(resolved(&keys, "cursor-auto"), Some(3.0));
    }

    #[test]
    fn resuelve_por_clave_exacta() {
        assert_eq!(resolved(&[("gpt-5.4", 2.5)], "gpt-5.4"), Some(2.5));
    }

    #[test]
    fn la_clave_exacta_gana_al_indice() {
        let keys = [("m", 1.0), ("anthropic/m", 2.0)];
        assert_eq!(resolved(&keys, "m"), Some(1.0));
    }

    #[test]
    fn resuelve_por_indice_sin_prefijo() {
        assert_eq!(resolved(&[("openai/gpt-x", 2.0)], "gpt-x"), Some(2.0));
    }

    #[test]
    fn sufijo_de_fecha() {
        let keys = [("claude-sonnet-4-5", 3.0)];
        assert_eq!(resolved(&keys, "claude-sonnet-4-5-20250929"), Some(3.0));
    }

    #[test]
    fn nombre_canonico_sin_arroba_ni_corchetes() {
        let keys = [("claude-opus-4-1", 15.0)];
        assert_eq!(resolved(&keys, "claude-opus-4-1@20250805[1m]"), Some(15.0));
        assert_eq!(resolved(&keys, "claude-opus-4-1[1m]"), Some(15.0));
    }

    #[test]
    fn prefijo_de_router() {
        assert_eq!(
            resolved(&[("gpt-5.4", 2.5)], "omniroute:gpt-5.4"),
            Some(2.5)
        );
        assert_eq!(
            resolved(&[("gpt-5.4", 2.5)], "OmniRoute:gpt-5.4"),
            Some(2.5)
        );
    }

    #[test]
    fn prefijo_mas_largo() {
        let keys = [("gpt-5.4", 2.5), ("gpt-5.4-mini", 0.75)];
        assert_eq!(resolved(&keys, "gpt-5.4-mini-preview"), Some(0.75));
        assert_eq!(resolved(&keys, "gpt-5.4-preview"), Some(2.5));
    }

    #[test]
    fn prefijo_con_cada_separador() {
        let keys = [("m-large", 2.0)];
        for model in ["m-large-v2", "m-large:v2", "m-large@v2"] {
            assert_eq!(resolved(&keys, model), Some(2.0), "{model}");
        }
    }

    #[test]
    fn prefijo_sin_separador_no_resuelve() {
        assert_eq!(resolved(&[("gpt-5.4", 2.5)], "gpt-5.40"), None);
    }

    #[test]
    fn prefijo_seguido_de_version_no_resuelve() {
        let keys = [("claude-opus-4", 15.0)];
        assert_eq!(resolved(&keys, "claude-opus-4-5"), None);
        assert_eq!(resolved(&keys, "claude-opus-4-10"), None);
        assert_eq!(resolved(&keys, "claude-opus-4-1.5"), None);
        assert_eq!(resolved(&keys, "claude-opus-4-100"), Some(15.0));
        assert_eq!(resolved(&keys, "claude-opus-4-1x"), Some(15.0));
    }

    #[test]
    fn prefijo_mas_largo_con_precio_cero() {
        let keys = [("m-large", 0.0), ("m", 1.0)];
        assert_eq!(resolved(&keys, "m-large-v2"), Some(1.0));
    }

    #[test]
    fn sin_distinguir_mayusculas() {
        assert_eq!(resolved(&[("Kimi-K2", 1.0)], "kimi-k2"), Some(1.0));
        assert_eq!(resolved(&[("Kimi-K2", 0.0)], "kimi-k2"), None);
    }

    #[test]
    fn sufijo_de_variante_una_sola_vez() {
        assert_eq!(
            resolved(&[("deepseek-v3", 0.3)], "deepseek-v3:cloud"),
            Some(0.3)
        );
        let keys = [("Q", 1.0)];
        assert_eq!(resolved(&keys, "q:thinking"), Some(1.0));
        assert_eq!(resolved(&keys, "q:CLOUD"), Some(1.0));
        assert_eq!(resolved(&keys, "q-tee"), Some(1.0));
        assert_eq!(resolved(&keys, "q:thinking:cloud"), None);
    }

    #[test]
    fn modelo_desconocido() {
        assert_eq!(resolved(&[("gpt-5.4", 2.5)], "modelo-inventado"), None);
    }

    #[test]
    fn la_resolucion_es_estable_con_varios_candidatos() {
        let keys = [("gpt-5", 1.25), ("gpt-5-mini", 0.25), ("gpt-5-nano", 0.05)];
        for _ in 0..20 {
            assert_eq!(resolved(&keys, "gpt-5-mini-high"), Some(0.25));
        }
    }

    #[test]
    fn rellena_huecos_sin_sustituir_y_conserva_el_origen() {
        let live = parse_litellm(
            &format!(r#"{{"gpt-x": {PRICED}, "openai/gpt-y": {PRICED}}}"#),
            Origin::Litellm,
        )
        .unwrap();
        let fallback = parse_litellm(
            &format!(
                r#"{{"gpt-x": {PRICED_2}, "solo-manual": {PRICED_2}, "openai/gpt-z": {PRICED_2}}}"#
            ),
            Origin::Manual,
        )
        .unwrap();
        let merged = live.merge_missing(&fallback);
        let x = merged.get("gpt-x").unwrap();
        assert_eq!(
            (x.rates[0], x.origin),
            (1.0, Origin::Litellm),
            "la descarga gana"
        );
        let manual = merged.get("solo-manual").unwrap();
        assert_eq!((manual.rates[0], manual.origin), (3.0, Origin::Manual));
        assert_eq!(merged.len(), 4);
        assert_eq!(
            merged.resolve("gpt-z").map(|e| e.origin),
            Some(Origin::Manual),
            "índice rehecho"
        );
        assert_eq!(
            merged.resolve("gpt-y").map(|e| e.origin),
            Some(Origin::Litellm)
        );
    }

    /// Fila con entrada y salida `input` USD/millón y, si se indica, su `agentboard_source`.
    fn row(input: f64, source: Option<&str>) -> String {
        let source = source.map_or(String::new(), |s| {
            format!(r#", "agentboard_source": "{s}""#)
        });
        let per_token = input / 1e6;
        format!(
            r#"{{"input_cost_per_token": {per_token}, "output_cost_per_token": {per_token}{source}}}"#
        )
    }

    fn price(input: f64) -> String {
        row(input, None)
    }

    fn manual(input: f64) -> String {
        row(input, Some("manual"))
    }

    fn models_dev(input: f64) -> String {
        row(input, Some("modelsdev"))
    }

    /// LiteLLM (`(clave, fila)`) completado con el relleno, como el embebido o el descargado.
    fn winner(
        litellm: &[(&str, String)],
        fallback: &[(&str, String)],
        model: &str,
    ) -> Option<(f64, Origin)> {
        let object = |rows: &[(&str, String)]| {
            let body: Vec<String> = rows.iter().map(|(k, v)| format!(r#""{k}": {v}"#)).collect();
            format!("{{{}}}", body.join(","))
        };
        let live = parse_litellm(&object(litellm), Origin::Litellm).unwrap();
        let fallback = parse_litellm(&object(fallback), Origin::Manual).unwrap();
        live.merge_missing(&fallback)
            .resolve(model)
            .map(|e| (e.rates[0], e.origin))
    }

    #[test]
    fn fabricante_presente_gana_a_manual_y_revendedor() {
        for maker in ["anthropic/claude-x", "claude-x"] {
            let litellm = [(maker, price(1.0)), ("vertex_ai/claude-x", price(2.0))];
            assert_eq!(
                winner(&litellm, &[("claude-x", manual(3.0))], "claude-x"),
                Some((1.0, Origin::Litellm)),
                "{maker}"
            );
        }
    }

    #[test]
    fn sin_fabricante_la_manual_gana_al_revendedor_con_precio() {
        let litellm = [
            ("vertex_ai/claude-x", price(2.0)),
            ("kyma/claude-x", price(4.0)),
        ];
        let fallback = [("claude-x", manual(3.0))];
        for model in ["claude-x", "claude-x-20241022", "claude-x@20241022"] {
            assert_eq!(
                winner(&litellm, &fallback, model),
                Some((3.0, Origin::Manual)),
                "{model}"
            );
        }
    }

    #[test]
    fn la_manual_gana_al_revendedor_de_la_variante_con_arroba() {
        let litellm = [("vertex_ai/claude-x@20241022", price(2.0))];
        assert_eq!(
            winner(&litellm, &[("claude-x", manual(3.0))], "claude-x@20241022"),
            Some((3.0, Origin::Manual))
        );
        assert_eq!(
            winner(&litellm, &[], "claude-x@20241022"),
            Some((2.0, Origin::Litellm)),
            "sin manual, el revendedor"
        );
    }

    #[test]
    fn sin_fabricante_ni_manual_gana_el_revendedor_con_precio() {
        let litellm = [("vertex_ai/claude-x", price(2.0))];
        assert_eq!(
            winner(&litellm, &[("claude-x", models_dev(5.0))], "claude-x"),
            Some((2.0, Origin::Litellm))
        );
    }

    #[test]
    fn el_revendedor_a_cero_no_gana_a_models_dev() {
        let litellm = [("vertex_ai/claude-x", price(0.0))];
        assert_eq!(
            winner(&litellm, &[("claude-x", models_dev(5.0))], "claude-x"),
            Some((5.0, Origin::ModelsDev))
        );
    }

    #[test]
    fn solo_models_dev() {
        assert_eq!(
            winner(&[], &[("claude-x", models_dev(5.0))], "claude-x"),
            Some((5.0, Origin::ModelsDev))
        );
    }

    #[test]
    fn umbral_enorme_no_desborda() {
        let e = keyed(
            "gpt-x",
            r#""input_cost_per_token": 1e-6, "output_cost_per_token": 2e-6,
               "input_cost_per_token_above_18446744073709552k_tokens": 2e-6"#,
        );
        assert_eq!(e.tier.map(|(n, _)| n), Some(u64::MAX));
    }

    #[test]
    fn el_relleno_lee_el_origen_de_cada_entrada() {
        let json = r#"{"a": {"input_cost_per_token": 1e-6, "agentboard_source": "modelsdev"},
                       "b": {"input_cost_per_token": 1e-6, "agentboard_source": "manual"},
                       "c": {"input_cost_per_token": 1e-6}}"#;
        let fallback = parse_litellm(json, Origin::Manual).unwrap();
        let origin = |k: &str| fallback.get(k).unwrap().origin;
        assert_eq!(
            [origin("a"), origin("b"), origin("c")],
            [Origin::ModelsDev, Origin::Manual, Origin::Manual]
        );
        let live = parse_litellm(json, Origin::Litellm).unwrap();
        assert_eq!(
            live.get("a").unwrap().origin,
            Origin::Litellm,
            "solo en el relleno"
        );
    }

    /// Los `expect` de `Catalog::embedded` no pueden fallar en producción: los JSON van dentro
    /// del binario y este test (que corre en CI) los parsea.
    #[test]
    fn los_json_empaquetados_se_cargan() {
        let snapshot = parse_litellm(SNAPSHOT_JSON, Origin::Snapshot).unwrap();
        let fallback = parse_litellm(FALLBACK_JSON, Origin::Manual).unwrap();
        assert!(
            snapshot.len() >= 100,
            "snapshot con {} modelos",
            snapshot.len()
        );
        assert!(!fallback.is_empty());
        assert!(Catalog::embedded().len() >= snapshot.len());
    }

    #[test]
    fn el_catalogo_embebido_une_snapshot_y_relleno() {
        let embedded = Catalog::embedded();
        assert!(embedded.len() >= 100);
        let fallback: Map<String, Value> = serde_json::from_str(FALLBACK_JSON).unwrap();
        let count = |o: Origin| embedded.entries.values().filter(|e| e.origin == o).count();
        let count_source = |s: &str| {
            fallback
                .values()
                .filter(|e| e["agentboard_source"] == s)
                .count()
        };
        assert_eq!(count(Origin::Manual), count_source("manual"));
        assert_eq!(count(Origin::ModelsDev), count_source("modelsdev"));
        assert_eq!(count(Origin::Snapshot) + fallback.len(), embedded.len());
        assert_eq!(count(Origin::Litellm), 0);
    }

    #[test]
    fn los_modelos_de_la_tabla_anterior_resuelven_en_el_embebido() {
        let manual: Map<String, Value> =
            serde_json::from_str(include_str!("../../../scripts/pricing-manual.json")).unwrap();
        for model in manual.keys() {
            assert!(Catalog::embedded().resolve(model).is_some(), "{model}");
        }
    }

    #[test]
    fn en_el_embebido_gana_el_precio_oficial_y_no_el_del_revendedor() {
        for (model, input, output, origin) in [
            ("claude-3-5-haiku", 0.8, 4.0, Origin::Manual),
            ("claude-3-5-haiku-20241022", 0.8, 4.0, Origin::Manual),
            ("gemini-3-flash", 0.5, 3.0, Origin::Snapshot),
        ] {
            let e = Catalog::embedded().resolve(model).unwrap();
            assert_eq!(e.origin, origin, "{model}");
            assert_rates(
                [e.rates[0], e.rates[1], 0.0, 0.0, 0.0],
                [input, output, 0.0, 0.0, 0.0],
            );
        }
    }

    #[test]
    fn en_el_embebido_gpt_5_y_gemini_2_5_pro_no_cobran_la_escritura_de_cache() {
        for model in ["gpt-5", "gemini-2.5-pro"] {
            let e = Catalog::embedded().resolve(model).unwrap();
            assert!(e.rates[0] > 0.0, "{model}");
            assert_eq!((e.rates[3], e.rates[4]), (0.0, 0.0), "{model}");
        }
    }

    #[test]
    fn el_embebido_ocupa_2_mib_o_menos() {
        assert!(SNAPSHOT_JSON.len() + FALLBACK_JSON.len() <= 2 * 1024 * 1024);
    }

    #[test]
    fn la_fecha_de_generacion_pasa_a_epoch_ms() {
        assert_eq!(
            parse_generated_at(r#"{"generatedAt": "2026-12-12T10:00:00.000Z", "models": 1}"#),
            Some(1_797_069_600_000)
        );
        assert_eq!(parse_generated_at(r#"{"generatedAt": "ayer"}"#), None);
        assert_eq!(parse_generated_at("{}"), None);
        assert!(embedded_generated_at() > 1_700_000_000_000);
    }

    #[test]
    fn json_que_no_es_objeto_es_error() {
        for bad in ["[]", "42", "<html></html>", ""] {
            assert!(parse_litellm(bad, Origin::Litellm).is_err(), "{bad}");
        }
    }
}
