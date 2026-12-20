export function Spinner({ label }: { label?: string }) {
  return (
    <div className="flex flex-col items-center justify-center gap-3 py-16 text-[var(--text-dim)]">
      <div className="spinner h-8 w-8" />
      {label && <span className="text-sm">{label}</span>}
    </div>
  );
}
export function ErrorBox({ message, onRetry }: { message: string; onRetry?: () => void }) {
  return (
    <div className="mx-auto my-16 max-w-md rounded-lg border border-[var(--border)] bg-[var(--bg-elev)] p-5 text-center">
      <div className="mb-2 text-sm font-semibold text-[var(--danger)]">Something went wrong</div>
      <div className="mb-4 break-words text-xs text-[var(--text-dim)]">{message}</div>
      {onRetry && (
        <button
          onClick={onRetry}
          className="rounded-md bg-[var(--accent)] px-3 py-1.5 text-sm font-semibold text-white hover:bg-[var(--accent-hover)]"
        >
          Retry
        </button>
      )}
    </div>
  );
}
