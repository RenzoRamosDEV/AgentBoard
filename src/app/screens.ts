import { lazy, type ComponentType } from "react";
import type { ScreenId } from "../lib/nav";
import { Overview } from "../screens/overview/Overview";
import type { ScreenProps } from "./App";

type Loader = () => Promise<{ default: ComponentType<ScreenProps> }>;
const as = <K extends string>(name: K) => (m: Record<K, ComponentType<ScreenProps>>) => ({ default: m[name] });

/** Cada pantalla salvo el Resumen va en su propio trozo y se descarga al abrirla. */
export const LOADERS = {
  daily: () => import("../screens/daily/Daily").then(as("Daily")),
  agent: () => import("../screens/agent/Agents").then(as("Agents")),
  model: () => import("../screens/model/Models").then(as("Models")),
  projects: () => import("../screens/projects/Projects").then(as("Projects")),
  activity: () => import("../screens/activity/Activity").then(as("Activity")),
  git: () => import("../screens/git/Git").then(as("Git")),
  tools: () => import("../screens/tools/Tools").then(as("Tools")),
  shell: () => import("../screens/shell/Shell").then(as("Shell")),
  skills: () => import("../screens/skills/Skills").then(as("Skills")),
  mcp: () => import("../screens/mcp/Mcp").then(as("Mcp")),
  agentTypes: () => import("../screens/agentTypes/AgentTypes").then(as("AgentTypes")),
  pricing: () => import("../screens/pricing/Pricing").then(as("Pricing")),
  settings: () => import("../screens/settings/Settings").then(as("Settings")),
  project: () => import("../screens/project/ProjectDetail").then(as("ProjectDetail")),
  session: () => import("../screens/session/SessionDetail").then(as("SessionDetail")),
  pull: () => import("../screens/git/PullRequestDetail").then(as("PullRequestDetail")),
} satisfies Record<Exclude<ScreenId, "overview"> | "project" | "session" | "pull", Loader>;

const { project, session, pull, ...lazyScreens } = LOADERS;

function lazyAll<K extends string>(loaders: Record<K, Loader>): Record<K, ComponentType<ScreenProps>> {
  const out = {} as Record<K, ComponentType<ScreenProps>>;
  for (const id of Object.keys(loaders) as K[]) out[id] = lazy(loaders[id]);
  return out;
}

export const SCREENS: Record<ScreenId, ComponentType<ScreenProps>> = { overview: Overview, ...lazyAll(lazyScreens) };

export const DETAILS = { project: lazy(project), session: lazy(session), pull: lazy(pull) };
