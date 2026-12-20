import { useEffect, useState } from "react";
import { useNavigate, useParams } from "react-router-dom";
import { Spinner, ErrorBox } from "../components/common/Spinner";
import { ipc } from "../ipc";
export default function ClipRedirect() {
  const { slug } = useParams<{ slug: string }>();
  const navigate = useNavigate();
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    const s = slug?.trim();
    if (!s) {
      setError("Missing clip link");
      return;
    }
    let cancelled = false;
    void (async () => {
      try {
        const c = await ipc.fetchClip(s);
        if (cancelled) return;
        if (!c.broadcasterLogin) {
          setError("Could not resolve the channel for this clip");
          return;
        }
        navigate(`/channel/${c.broadcasterLogin}?clip=${c.slug}`, { replace: true });
      } catch (e) {
        if (!cancelled) setError(String(e));
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [slug]);
  if (error) return <ErrorBox message={error} onRetry={() => navigate("/")} />;
  return <Spinner label="Opening clip…" />;
}
