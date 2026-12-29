import { api, type GithubAccount } from "./api";
import { NOT_LIVE, useQuery, type QuerySnapshot } from "./query";

/** Cuenta de GitHub conectada (`null` sin cuenta), compartida por Ajustes, el Resumen y Git. */
export const useGithubAccount = (): QuerySnapshot<GithubAccount | null> => useQuery<GithubAccount | null>("github_account", "", () => api.githubAccount(), NOT_LIVE);
