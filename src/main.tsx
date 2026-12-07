import { render } from "preact";
import { HashRouter } from "react-router-dom";
import "@/styles/tokens.css";
import App from "@/App";

render(
  <HashRouter>
    <App />
  </HashRouter>,
  document.getElementById("root")!
);
