import React from "react";
import { createRoot } from "react-dom/client";
import App from "./app/App";
import "./styles";
import { BackgroundProvider } from "./shared/background/background-context";
import { ToolbarSubmenu } from "./app/components/ToolbarSubmenu";

const submenu=new URLSearchParams(location.search).get("toolbar-submenu");
if(submenu)document.documentElement.classList.add("submenu-document");
createRoot(document.getElementById("root")!).render(<React.StrictMode>{submenu?<ToolbarSubmenu group={submenu}/>:<BackgroundProvider><App/></BackgroundProvider>}</React.StrictMode>);
