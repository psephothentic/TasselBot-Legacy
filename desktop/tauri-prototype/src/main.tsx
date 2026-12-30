import { Component } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./app/App";
import "./styles.css";

type BoundaryState = { failed: boolean; retryKey: number };

/** Keep a frontend exception visible and recoverable instead of leaving a blank webview. */
class AppErrorBoundary extends Component<Record<string, never>, BoundaryState> {
  state: BoundaryState = { failed: false, retryKey: 0 };

  static getDerivedStateFromError(): Partial<BoundaryState> {
    return { failed: true };
  }

  retry = () => {
    this.setState((state) => ({ failed: false, retryKey: state.retryKey + 1 }));
  };

  render() {
    if (this.state.failed) {
      return (
        <main className="startup-error" role="alert">
          <div className="startup-error-mark" aria-hidden="true">T</div>
          <h1>TasselBot could not display this workspace</h1>
          <p>The interface encountered a rendering error. Your Rust runtime and saved workspace data are unchanged.</p>
          <button type="button" className="primary-button" onClick={this.retry}>Try again</button>
        </main>
      );
    }
    return <App key={this.state.retryKey} />;
  }
}

const existingRoot = document.getElementById("root");
const rootElement = existingRoot ?? document.body.appendChild(document.createElement("div"));
createRoot(rootElement).render(
  existingRoot ? <AppErrorBoundary /> : (
    <main className="startup-error" role="alert">
      <h1>TasselBot could not start</h1>
      <p>The application window is missing its frontend mount point. Close and reopen the app.</p>
    </main>
  ),
);
