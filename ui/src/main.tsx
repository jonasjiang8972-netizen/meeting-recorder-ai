import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { OverlayRoot } from "./OverlayRoot";
import "./styles.css";

const overlay = window.location.hash === "#overlay";
if (overlay) document.documentElement.classList.add("overlay-window");

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    {overlay ? <OverlayRoot /> : <App />}
  </React.StrictMode>,
);
