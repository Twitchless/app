import { Component, type ErrorInfo, type ReactNode } from "react";
import { ipc } from "../../ipc";
interface Props {
  children: ReactNode;
  scope?: "shell" | "route";
  onReset?: () => void;
}
interface State {
  error: Error | null;
  detail: string;
  copied: boolean;
}
export default class ErrorBoundary extends Component<Props, State> {
  state: State = { error: null, detail: "", copied: false };
  static getDerivedStateFromError(error: Error): Partial<State> {
    return { error };
  }
  componentDidCatch(error: Error, info: ErrorInfo) {
    const detail = info.componentStack ?? "";
    this.setState({ detail });
    console.error("ErrorBoundary caught:", error, detail);
    void ipc
      .logFrontendError(
        `${error.name}: ${error.message}`,
        `scope=${this.props.scope ?? "route"}\nurl=${window.location.hash}\n${detail}`,
      )
      .catch(() => {});
  }
  private copy = () => {
    const text = `${this.state.error?.name}: ${this.state.error?.message}\n${window.location.hash}\n${this.state.detail}`;
    void navigator.clipboard?.writeText(text).catch(() => {});
    this.setState({ copied: true });
    window.setTimeout(() => this.setState({ copied: false }), 1800);
  };
  render() {
    if (!this.state.error) return this.props.children;
    const shell = this.props.scope === "shell";
    return (
      <div
        className={`flex flex-col items-center justify-center gap-3 p-8 text-center ${shell ? "h-screen w-screen bg-[var(--bg)] text-[var(--text)]" : "h-full"}`}
      >
        <div className="text-lg font-bold text-[var(--danger)]">Something went wrong</div>
        <div className="max-w-lg text-sm text-[var(--text-dim)]">{this.state.error.message}</div>
        <div className="flex flex-wrap items-center justify-center gap-2">
          <button
            onClick={() => {
              this.props.onReset?.();
              this.setState({ error: null, detail: "" });
            }}
            className="rounded-md bg-[var(--accent)] px-4 py-2 text-sm font-semibold text-white hover:bg-[var(--accent-hover)]"
          >
            Try again
          </button>
          <button
            onClick={() => {
              window.location.hash = "#/";
              this.setState({ error: null, detail: "" });
            }}
            className="rounded-md border border-[var(--border)] px-4 py-2 text-sm hover:bg-[var(--bg-hover)]"
          >
            Go to Home
          </button>
          <button
            onClick={() => window.location.reload()}
            className="rounded-md border border-[var(--border)] px-4 py-2 text-sm hover:bg-[var(--bg-hover)]"
          >
            Reload app
          </button>
          <button
            onClick={this.copy}
            className="rounded-md border border-[var(--border)] px-4 py-2 text-sm text-[var(--text-dim)] hover:bg-[var(--bg-hover)]"
          >
            {this.state.copied ? "Copied" : "Copy error"}
          </button>
        </div>
        <div className="max-w-xl text-xs text-[var(--text-dim)]">
          This was written to the app log, so it will show up in Copy diagnostics in Settings.
        </div>
      </div>
    );
  }
}
