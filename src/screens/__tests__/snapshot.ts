/** Snapshot del Resumen de ejemplo con los apartados que cada test sustituye. */
import { createMockHandler } from "../../dev/mock";

const base = createMockHandler();

export const br = (key: string, calls: number, errors = 0, costUsd = 0, extra: Record<string, unknown> = {}) => ({ key, label: key, costUsd, calls, errors, cacheHit: 0, hasPrice: true, sessions: 1, overheadTokens: 0, ...extra });

export const snapshotWith = (patch: Record<string, unknown>) => (a: Record<string, unknown>) => ({ ...(base("get_dashboard_snapshot", a) as object), ...patch });
