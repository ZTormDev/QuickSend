import { mount } from "svelte";
import "./app.css";
import App from "./App.svelte";

// Block the browser context menu and text selection outside inputs: it should feel native.
window.addEventListener("contextmenu", (e) => e.preventDefault());

// app.css draws the window outline on Linux.
if (navigator.userAgent.includes("Linux")) document.documentElement.classList.add("linux");

export default mount(App, { target: document.getElementById("app") });
