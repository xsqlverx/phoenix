import { createRoot } from "react-dom/client";

function App() {
  return (
    <main style={{ display: "grid", placeItems: "center", minHeight: "100vh", fontFamily: "system-ui" }}>
      <h1>Phoenix</h1>
    </main>
  );
}

createRoot(document.getElementById("root")!).render(<App />);
