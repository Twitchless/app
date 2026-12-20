import { useState, useRef, useEffect } from "react";
import { useLocation, useNavigate } from "react-router-dom";
import { Search, User, LogOut, PanelRight, PanelRightClose } from "lucide-react";
import { useAuth } from "../../store/auth";
import { useSettings } from "../../store/settings";
export default function TopBar() {
  const navigate = useNavigate();
  const location = useLocation();
  const { session, login, logout, busy } = useAuth();
  const chatCollapsed = useSettings((s) => s.settings.chatCollapsed);
  const updateSettings = useSettings((s) => s.update);
  const onChannel = /^\/channel\/[^/]+\/?$/.test(location.pathname);
  const [q, setQ] = useState("");
  const [menuOpen, setMenuOpen] = useState(false);
  const menuRef = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const onClick = (e: MouseEvent) => {
      if (menuRef.current && !menuRef.current.contains(e.target as Node)) setMenuOpen(false);
    };
    document.addEventListener("mousedown", onClick);
    return () => document.removeEventListener("mousedown", onClick);
  }, []);
  const submit = (e: React.FormEvent) => {
    e.preventDefault();
    if (q.trim()) {
      navigate(`/search?q=${encodeURIComponent(q.trim())}`);
      setQ("");
    }
  };
  return (
    <div className="flex h-12 shrink-0 items-center gap-3 border-b border-[var(--border)] px-4">
      <form onSubmit={submit} className="flex-1">
        <div className="flex items-center gap-2 rounded-md border border-[var(--border)] bg-[var(--bg)] px-3 py-1.5 focus-within:border-[var(--accent)]">
          <Search size={16} className="text-[var(--text-dim)]" />
          <input
            value={q}
            onChange={(e) => setQ(e.target.value)}
            placeholder="Search channels and categories"
            className="w-full bg-transparent text-sm outline-none placeholder:text-[var(--text-dim)]"
          />
        </div>
      </form>
      {onChannel && (
        <button
          onClick={() => updateSettings({ chatCollapsed: !chatCollapsed })}
          className="shrink-0 p-1.5 text-[var(--text-dim)] hover:text-[var(--text)]"
          title={chatCollapsed ? "Show chat" : "Hide chat"}
          aria-label={chatCollapsed ? "Show chat" : "Hide chat"}
        >
          {chatCollapsed ? <PanelRight size={20} /> : <PanelRightClose size={20} />}
        </button>
      )}
      <div className="relative" ref={menuRef}>
        {session?.loggedIn ? (
          <>
            <button
              onClick={() => setMenuOpen((v) => !v)}
              className="flex items-center gap-2 rounded-full hover:opacity-80"
              title={session.userLogin}
            >
              {session.avatar ? (
                <img
                  src={session.avatar}
                  alt=""
                  className="h-8 w-8 rounded-full object-cover"
                  onError={(e) => {
                    (e.currentTarget as HTMLImageElement).style.display = "none";
                    const fb = (e.currentTarget as HTMLImageElement).nextElementSibling as HTMLElement | null;
                    if (fb) fb.style.display = "flex";
                  }}
                />
              ) : null}
              <div
                className="h-8 w-8 items-center justify-center rounded-full bg-[var(--accent)] text-sm font-bold uppercase text-white"
                style={{ display: session.avatar ? "none" : "flex" }}
              >
                {session.userLogin.charAt(0)}
              </div>
            </button>
            {menuOpen && (
              <div className="absolute right-0 top-10 z-50 w-44 rounded-md border border-[var(--border)] bg-[var(--bg-elev)] py-1 shadow-lg">
                <div className="px-3 py-1.5 text-xs text-[var(--text-dim)]">{session.userLogin}</div>
                <button
                  onClick={async () => { setMenuOpen(false); await logout(); navigate("/"); }}
                  className="flex w-full items-center gap-2 px-3 py-2 text-sm text-[var(--danger)] hover:bg-[var(--bg-hover)]"
                >
                  <LogOut size={14} /> Log out
                </button>
              </div>
            )}
          </>
        ) : (
          <button
            onClick={() => navigate("/login")}
            disabled={busy}
            className="flex items-center gap-2 rounded-md bg-[var(--accent)] px-3 py-1.5 text-sm font-semibold text-white hover:bg-[var(--accent-hover)] disabled:opacity-50"
          >
            <User size={15} /> Log in
          </button>
        )}
      </div>
    </div>
  );
}
