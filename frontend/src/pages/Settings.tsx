import { useAppStore } from "../store";

export function Settings() {
  const theme = useAppStore((s) => s.theme);
  const setTheme = useAppStore((s) => s.setTheme);
  return (
    <div className="card">
      <h2>Settings</h2>
      <button onClick={() => setTheme(theme === "dark" ? "light" : "dark")}>
        Switch to {theme === "dark" ? "light" : "dark"} theme
      </button>
      <p className="muted">The API binds to localhost by default. Set an auth token before exposing the UI on the LAN.</p>
    </div>
  );
}
