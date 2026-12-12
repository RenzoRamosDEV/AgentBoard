# Avisos de terceros

AgentBoard incluye código adaptado y datos de los proyectos siguientes, distribuidos bajo la
licencia MIT. El texto de la licencia está al final de este fichero.

## codeburn

- Proyecto: https://github.com/getagentseal/codeburn
- Uso: lógica adaptada del catálogo de precios (saneamiento, valores derivados de caché, tramos de
  contexto largo, índice sin prefijo, resolución de nombres de modelo) y tablas copiadas
  `BUILTIN_ALIASES` y `ROUTER_PREFIXES` (`src-tauri/src/pricing/aliases.rs`), de la revisión
  `8afda100f43806eb221c162a5c3964bb03073f5d`.
- Copyright (c) 2026 AgentSeal

## LiteLLM

- Proyecto: https://github.com/BerriAI/litellm
- Uso: datos de precios de `model_prices_and_context_window.json`, embebidos en
  `src-tauri/data/litellm-snapshot.json` y descargados en tiempo de ejecución.
- Copyright (c) 2023 Berri AI (MIT; excepto `litellm/enterprise/`, que no se usa)

## models.dev

- Proyecto: https://github.com/sst/models.dev
- Uso: precios de modelos de fabricantes que LiteLLM no trae, en `src-tauri/data/pricing-fallback.json`
  (entradas con `"agentboard_source": "modelsdev"`).
- Copyright (c) 2025 models.dev

## Licencia MIT

```
Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```
