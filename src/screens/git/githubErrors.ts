import { msg, t } from "../../lib/i18n";

/** Códigos de error de las peticiones a GitHub; cualquier otro texto se muestra tal cual. */
const ERRORS: Record<string, string> = {
  offline: msg("No se pudo conectar con GitHub"),
  not_found: msg("No se encontró la pull request o la cuenta de GitHub conectada no tiene acceso."),
  unauthorized: msg("GitHub rechazó la cuenta conectada; vuelve a conectarla en Ajustes."),
  rate_limited: msg("Se alcanzó el límite de peticiones de GitHub; prueba más tarde."),
};

/** Motivo breve por el que no se pudieron leer las pull requests de un repo. */
const REASONS: Record<string, string> = {
  offline: msg("sin conexión"),
  not_found: msg("sin acceso (privado o inexistente)"),
  unauthorized: msg("la cuenta conectada no está autorizada"),
  rate_limited: msg("límite de peticiones de GitHub alcanzado"),
};

export const githubErrorText = (code: string) => (code in ERRORS ? t(ERRORS[code]) : code);

export const repoFailureText = (reason: string) => (reason in REASONS ? t(REASONS[reason]) : reason);
