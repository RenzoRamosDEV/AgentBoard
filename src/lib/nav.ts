/** Pantallas de la app, sus grupos en la barra lateral y la pantalla recordada en el equipo. */

export type ScreenId =
  | "overview"
  | "daily"
  | "agent"
  | "model"
  | "projects"
  | "activity"
  | "git"
  | "tools"
  | "shell"
  | "skills"
  | "mcp"
  | "agentTypes"
  | "pricing"
  | "settings";

export interface NavItem {
  id: ScreenId;
  title: string;
  question: string;
  /** Trazos SVG de 24 × 24. */
  icon: string;
  isNew?: boolean;
}

export interface NavGroup {
  label: string;
  items: NavItem[];
}

export const NAV_GROUPS: NavGroup[] = [
  {
    label: "Coste",
    items: [
      { id: "overview", title: "Resumen", question: "Todo de un vistazo", icon: "M3 3h7v9H3zM14 3h7v5h-7zM14 12h7v9h-7zM3 16h7v5H3z" },
      { id: "daily", title: "Gasto diario", question: "¿Cuánto gasto cada día?", icon: "M4 20V10M10 20V4M16 20v-7M22 20H2" },
      { id: "agent", title: "Por agente", question: "¿Qué agente uso más?", icon: "M12 8V4H8M4 8h16v12H4zM2 14h2M20 14h2M9 13v2M15 13v2" },
      { id: "model", title: "Por modelo", question: "¿Uso el modelo adecuado?", icon: "M12 2 2 7l10 5 10-5zM2 17l10 5 10-5M2 12l10 5 10-5" },
    ],
  },
  {
    label: "Trabajo",
    items: [
      { id: "projects", title: "Proyectos", question: "¿Qué proyecto se lleva el gasto y por qué?", icon: "M3 7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z" },
      { id: "activity", title: "Por actividad", question: "¿En qué se va el gasto?", icon: "M22 12h-4l-3 9L9 3l-3 9H2" },
      { id: "git", title: "Git", question: "¿Cuánto me cuesta cada rama y cada commit?", icon: "M6 3v12M18 9a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM6 21a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM18 9a9 9 0 0 1-9 9", isNew: true },
    ],
  },
  {
    label: "Herramientas",
    items: [
      { id: "tools", title: "Herramientas", question: "¿Qué herramientas usa y dónde fallan?", icon: "M14.7 6.3a4 4 0 0 0-5.4 5.4L3 18l3 3 6.3-6.3a4 4 0 0 0 5.4-5.4l-2.5 2.5-2.4-.6-.6-2.4z" },
      { id: "shell", title: "Comandos de shell", question: "¿Qué comandos ejecuta?", icon: "M4 17l6-6-6-6M12 19h8" },
      { id: "skills", title: "Skills y subagentes", question: "¿Qué skills y subagentes invoco?", icon: "M12 3l2.5 5 5.5.8-4 3.9.9 5.5-4.9-2.6-4.9 2.6.9-5.5-4-3.9 5.5-.8z" },
      { id: "mcp", title: "Servidores MCP", question: "¿Qué servidores MCP uso?", icon: "M4 4h16v6H4zM4 14h16v6H4zM8 7h.01M8 17h.01" },
      { id: "agentTypes", title: "Tipos de agente", question: "¿Cuánto cuestan los subagentes de cada agente?", icon: "M12 4a3 3 0 1 0 0 6 3 3 0 0 0 0-6zM5 20a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM19 20a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM12 10v2M12 12l-5 2M12 12l5 2" },
    ],
  },
  {
    label: "Configuración",
    items: [
      { id: "pricing", title: "Precios", question: "¿Están bien los precios? ¿Voy dentro del presupuesto?", icon: "M20.6 13.4 13.4 20.6a2 2 0 0 1-2.8 0L3 13V3h10l7.6 7.6a2 2 0 0 1 0 2.8zM7.5 7.5h.01" },
      { id: "settings", title: "Ajustes", question: "Apariencia, datos, cuenta de GitHub y presupuesto", icon: "M12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6zM19.4 15a1.7 1.7 0 0 0 .3 1.8l.1.1a2 2 0 1 1-2.8 2.8l-.1-.1a1.7 1.7 0 0 0-1.8-.3 1.7 1.7 0 0 0-1 1.5V21a2 2 0 1 1-4 0v-.1a1.7 1.7 0 0 0-1.1-1.5 1.7 1.7 0 0 0-1.8.3l-.1.1a2 2 0 1 1-2.8-2.8l.1-.1a1.7 1.7 0 0 0 .3-1.8 1.7 1.7 0 0 0-1.5-1H3a2 2 0 1 1 0-4h.1a1.7 1.7 0 0 0 1.5-1.1 1.7 1.7 0 0 0-.3-1.8l-.1-.1a2 2 0 1 1 2.8-2.8l.1.1a1.7 1.7 0 0 0 1.8.3H9a1.7 1.7 0 0 0 1-1.5V3a2 2 0 1 1 4 0v.1a1.7 1.7 0 0 0 1 1.5 1.7 1.7 0 0 0 1.8-.3l.1-.1a2 2 0 1 1 2.8 2.8l-.1.1a1.7 1.7 0 0 0-.3 1.8V9a1.7 1.7 0 0 0 1.5 1H21a2 2 0 1 1 0 4h-.1a1.7 1.7 0 0 0-1.5 1z" },
    ],
  },
];

const ITEMS = new Map(NAV_GROUPS.flatMap((g) => g.items).map((i) => [i.id, i]));

export const screenInfo = (id: ScreenId): NavItem => ITEMS.get(id)!;

export const isScreen = (x: unknown): x is ScreenId => typeof x === "string" && ITEMS.has(x as ScreenId);

export const SCREEN_KEY = "agentboard.screen";

type Storage = { getItem(k: string): string | null; setItem(k: string, v: string): void };

/** La última pantalla abierta en el equipo; Resumen si no hay o no existe. */
export function loadScreen(storage: Storage | null): ScreenId {
  try {
    const saved = storage?.getItem(SCREEN_KEY);
    return isScreen(saved) ? saved : "overview";
  } catch {
    return "overview";
  }
}

export function saveScreen(id: ScreenId, storage: Storage | null) {
  try {
    storage?.setItem(SCREEN_KEY, id);
  } catch {
    // sin almacenamiento: vale para esta sesión
  }
}
