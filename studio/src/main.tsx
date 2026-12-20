import React from "react";
import ReactDOM from "react-dom/client";
import "katex/dist/katex.min.css";
import "./index.css";
import App from "./App";

/** Shows what went wrong instead of an empty window if a component throws. */
class ErrorBoundary extends React.Component<{ children: React.ReactNode }, { error: Error | null }> {
  state: { error: Error | null } = { error: null };
  static getDerivedStateFromError(error: Error) {
    return { error };
  }
  componentDidCatch(error: Error, info: React.ErrorInfo) {
    console.error("FIRMA Studio error", error, info.componentStack);
  }
  render() {
    const { error } = this.state;
    if (!error) return this.props.children;
    return (
      <div style={{ padding: 32, fontFamily: "Inter, Segoe UI, sans-serif", color: "#2b2a27", background: "#eceae4", minHeight: "100vh" }}>
        <h1 style={{ fontSize: 18, fontWeight: 600, marginBottom: 8 }}>FIRMA Studio hit an error</h1>
        <p style={{ fontSize: 14, marginBottom: 12 }}>
          Your open files are kept (they are restored on restart). Press Try again to return to the editor.
        </p>
        <pre style={{ fontSize: 12, whiteSpace: "pre-wrap", background: "#f5f3ee", border: "1px solid #c9c4ba", borderRadius: 8, padding: 12 }}>
          {error.message}
        </pre>
        <button
          onClick={() => this.setState({ error: null })}
          style={{ marginTop: 12, padding: "6px 14px", borderRadius: 6, background: "#2b6c8a", color: "#fff", border: 0, cursor: "pointer" }}
        >
          Try again
        </button>
      </div>
    );
  }
}

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <ErrorBoundary>
      <App />
    </ErrorBoundary>
  </React.StrictMode>
);
