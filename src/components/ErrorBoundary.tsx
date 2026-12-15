import { Component, type ErrorInfo, type ReactNode } from "react";
import { t } from "../lib/i18n";

interface Props {
  fallback: (error: Error, reset: () => void) => ReactNode;
  children: ReactNode;
}

/** Contiene los errores al pintar `children`: en su lugar muestra `fallback` en vez de desmontar la app. */
export class ErrorBoundary extends Component<Props, { error: Error | null }> {
  state = { error: null as Error | null };

  static getDerivedStateFromError(error: unknown) {
    return { error: error instanceof Error ? error : new Error(String(error)) };
  }

  componentDidCatch(error: unknown, info: ErrorInfo) {
    console.error(error, info.componentStack);
  }

  reset = () => this.setState({ error: null });

  render() {
    return this.state.error ? this.props.fallback(this.state.error, this.reset) : this.props.children;
  }
}

/** Último recurso de una ventana: un aviso mínimo para que nunca quede vacía. */
export function RootBoundary({ children, onReload = () => window.location.reload() }: { children: ReactNode; onReload?: () => void }) {
  return (
    <ErrorBoundary
      fallback={() => (
        <div className="error-state" role="alert">
          <p className="error-title">{t("Algo salió mal")}</p>
          <button type="button" className="btn btn-secondary" onClick={onReload}>
            {t("Recargar")}
          </button>
        </div>
      )}
    >
      {children}
    </ErrorBoundary>
  );
}
