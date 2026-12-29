/**
 * Recuerda el último resultado de `fn` mientras no cambien sus argumentos (comparados con
 * `Object.is`) ni el idioma. Para las columnas de las tablas: crearlas en cada pintado daba un
 * array nuevo que obligaba a la tabla a volver a ordenar todas las filas. Sus textos salen de
 * `t()`, por eso el idioma forma parte de la clave.
 */
import { getLang } from "./i18n";

export function memoLast<A extends unknown[], R>(fn: (...args: A) => R): (...args: A) => R {
  let last: { lang: string; args: A; value: R } | null = null;
  return (...args: A) => {
    const lang = getLang();
    if (last && last.lang === lang && last.args.length === args.length && last.args.every((a, i) => Object.is(a, args[i]))) return last.value;
    last = { lang, args, value: fn(...args) };
    return last.value;
  };
}
