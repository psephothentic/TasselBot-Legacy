import { createRoot } from "react-dom/client";
import { App } from "./app/App";
import "./styles.css";

const rootElement = document.getElementById("root");

if (!rootElement) {
  throw new Error("TasselBot prototype root element is missing");
}

const root = createRoot(rootElement);

try {
  root.render(<App />);
} catch (error: unknown) {
  const message = error instanceof Error ? error.message : "The native workspace could not start.";
  root.render(<main className="startup-error"><h1>TasselBot could not start</h1><p>{message}</p></main>);
}
