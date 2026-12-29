import { useRef } from "react";
import { NOT_LIVE, retryQuery, useQuery, type QuerySnapshot } from "../../lib/query";
import { githubErrorText } from "./githubErrors";

/**
 * Consulta a GitHub con caché en el backend: «Reintentar» la repite saltándose esa caché y el
 * error llega ya traducido.
 */
export function useGithubQuery<T>(cmd: string, key: string, fetch: (force: boolean) => Promise<T>): { snap: QuerySnapshot<T>; retry: () => void } {
  const force = useRef(false);
  const snap = useQuery<T>(cmd, key, () => {
    const forced = force.current;
    force.current = false;
    return fetch(forced);
  }, NOT_LIVE);
  const retry = () => {
    force.current = true;
    retryQuery(cmd, key);
  };
  return { snap: { ...snap, error: snap.error && githubErrorText(snap.error) }, retry };
}
