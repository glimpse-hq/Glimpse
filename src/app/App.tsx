import { lazy, Suspense, useEffect } from "react";
import "./App.css";

const SettingsWindow = lazy(() => import("./SettingsWindow"));

function App() {
  useEffect(() => {
    const handleContextMenu = (event: MouseEvent) => {
      event.preventDefault();
    };
    document.addEventListener("contextmenu", handleContextMenu);
    return () => document.removeEventListener("contextmenu", handleContextMenu);
  }, []);

  useEffect(() => {
    const body = document.body;
    const html = document.documentElement;
    html.style.backgroundColor = "var(--color-bg-secondary)";
    body.style.backgroundColor = "var(--color-bg-secondary)";
    return () => {
      html.style.backgroundColor = "";
      body.style.backgroundColor = "";
    };
  }, []);

  return (
    <Suspense
      fallback={
        <div className="settings-view h-screen w-screen overflow-hidden bg-surface-secondary" />
      }
    >
      <SettingsWindow />
    </Suspense>
  );
}

export default App;
