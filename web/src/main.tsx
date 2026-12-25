import { render } from "preact";
import "./base.css";
import { App } from "./app";
import { start } from "./router";

start();
render(<App />, document.getElementById("app")!);
