import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import {installDropNavigationGuard} from "./stitch/dropNavigationGuard";

const removeDropGuard=installDropNavigationGuard(document);
if(import.meta.hot)import.meta.hot.dispose(removeDropGuard);

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
