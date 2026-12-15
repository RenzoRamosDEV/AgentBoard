import { useEffect, useReducer, useState } from "react";
import { api, type DeviceCode } from "../../lib/api";
import { useGithubAccount } from "../../lib/githubAccount";
import { msg, t } from "../../lib/i18n";
import { queryStore } from "../../lib/query";
import { Skeleton } from "../../components/Card";
import { GithubMark } from "../../components/GithubMark";
import { Identicon, useGithubProfile } from "../overview/GithubPanel";
import { accountReducer, formatCountdown, toAccountError, type AccountError } from "./githubAccount";

const ERRORS: Record<AccountError, string> = {
  expired: msg("El código ha caducado"),
  denied: msg("Has denegado el acceso en GitHub"),
  offline: msg("Sin conexión con GitHub"),
  keychain: msg("No se pudo acceder al almacén de credenciales del sistema"),
  unexpected: msg("No se pudo conectar con GitHub"),
};
const errorText = (error: AccountError) => t(ERRORS[error]);

function ConnectButton({ label, onClick }: { label: string; onClick: () => void }) {
  return (
    <button type="button" className="btn btn-primary with-icon" onClick={onClick}>
      <GithubMark />
      {label}
    </button>
  );
}

function Waiting({ code, cancel }: { code: DeviceCode; cancel: () => void }) {
  const [now, setNow] = useState(Date.now);
  const [copied, setCopied] = useState(false);
  useEffect(() => {
    const id = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(id);
  }, []);
  return (
    <div className="settings-stack">
      <p className="note">{t("Escribe este código en GitHub para autorizar AgentBoard:")}</p>
      <div className="settings-row">
        <span className="mono gh-user-code">{code.userCode}</span>
        <button
          type="button"
          className="btn btn-sm"
          onClick={() => {
            void navigator.clipboard?.writeText(code.userCode);
            setCopied(true);
          }}
        >
          {copied ? t("Copiado") : t("Copiar")}
        </button>
      </div>
      <div className="settings-row">
        <button type="button" className="btn btn-primary" onClick={() => void api.githubOpen("device")}>
          {t("Abrir GitHub")}
        </button>
        <button type="button" className="btn" onClick={cancel}>
          {t("Cancelar")}
        </button>
        <span className="muted">
          {t("Caduca en")} <span className="mono">{formatCountdown(code.expiresAt - now)}</span>
        </span>
      </div>
    </div>
  );
}

function Connected({ login, disconnect, error }: { login: string; disconnect: () => void; error: string | null }) {
  const profile = useGithubProfile(login).data;
  return (
    <div className="settings-stack">
      <div className="gh-id">
        {profile?.avatarDataUrl ? <img className="gh-avatar" src={profile.avatarDataUrl} alt={login} width={48} height={48} /> : <Identicon login={login} />}
        <div>
          {profile?.name && <div className="gh-name">{profile.name}</div>}
          <div className="mono muted gh-login with-icon">
            <GithubMark />
            <span>@{login}</span>
          </div>
        </div>
        <button type="button" className="btn" onClick={disconnect}>
          {t("Desconectar")}
        </button>
      </div>
      {error && (
        <p role="alert" className="field-error">
          {error}
        </p>
      )}
    </div>
  );
}

/** Conexión de la cuenta de GitHub con el flujo de dispositivo: el token nunca pasa por la interfaz. */
export function GithubAccountSection() {
  const account = useGithubAccount();
  const [state, dispatch] = useReducer(accountReducer, { kind: "disconnected" });
  const [revoke, setRevoke] = useState(false);
  const [logoutError, setLogoutError] = useState<string | null>(null);

  useEffect(() => {
    if (account.data !== undefined) dispatch({ type: "loaded", account: account.data });
  }, [account.data]);

  const connect = async () => {
    setRevoke(false);
    let code: DeviceCode;
    try {
      code = await api.githubLoginStart();
    } catch (e) {
      return dispatch({ type: "startFailed", error: String(e) });
    }
    dispatch({ type: "code", code });
    try {
      dispatch({ type: "connected", account: await api.githubLoginWait() });
      queryStore.invalidateAll();
    } catch (e) {
      dispatch({ type: "failed", error: String(e) });
    }
  };

  const cancel = () => {
    dispatch({ type: "disconnected" });
    void api.githubLoginCancel();
  };

  const disconnect = async () => {
    try {
      await api.githubLogout();
    } catch (e) {
      return setLogoutError(errorText(toAccountError(String(e))));
    }
    setLogoutError(null);
    setRevoke(true);
    dispatch({ type: "disconnected" });
    queryStore.invalidateAll();
  };

  if (account.data === undefined && !account.error) return <Skeleton height={80} />;
  switch (state.kind) {
    case "waiting":
      return <Waiting code={state.code} cancel={cancel} />;
    case "connected":
      return <Connected login={state.login} disconnect={() => void disconnect()} error={logoutError} />;
    case "error":
      return (
        <div className="settings-stack">
          <p role="alert" className="field-error">
            {errorText(state.error)}
          </p>
          <div>
            <button type="button" className="btn btn-primary" onClick={() => void connect()}>
              {t("Reintentar")}
            </button>
          </div>
        </div>
      );
    case "disconnected":
      return (
        <div className="settings-stack">
          <p className="note">{t("Conecta tu cuenta para ver tu perfil y contar tus commits en Git. AgentBoard guarda el acceso en el almacén de credenciales del sistema.")}</p>
          <div>
            <ConnectButton label={t("Conectar con GitHub")} onClick={() => void connect()} />
          </div>
          {revoke && (
            <div>
              <button type="button" className="btn btn-ghost btn-sm" onClick={() => void api.githubOpen("revoke")}>
                {t("Revocar el acceso en GitHub")}
              </button>
            </div>
          )}
        </div>
      );
  }
}
