import "../../desktop/src/fonts.css";
import "../../desktop/src/app.css";
import "./mobile.css";
import { mount } from "svelte";
import App from "./App.svelte";

mount(App, { target: document.getElementById("app")! });
