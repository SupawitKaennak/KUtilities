import React from "react";
import { createRoot } from "react-dom/client";
import App from "./app/App";
import "./styles";
import { BackgroundProvider } from "./shared/background/background-context";

createRoot(document.getElementById("root")!).render(<React.StrictMode><BackgroundProvider><App/></BackgroundProvider></React.StrictMode>);
